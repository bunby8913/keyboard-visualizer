<script setup lang="ts">
import { computed, ref, watch, onBeforeUnmount, onMounted } from 'vue'
import { CircleDot, MoreHorizontal, MousePointerClick } from '@lucide/vue'
import type { KeyEntry } from '../lib/types'
import { isTauri, exportVil, importVil, backupsDir } from '../lib/api'
import { useDevice } from '../composables/useDevice'
import { useProfile } from '../composables/useProfile'
import { useDraft } from '../composables/useDraft'
import { useSettings } from '../composables/useSettings'
import { useConfirm } from '../composables/useConfirm'
import { useToast } from '../composables/useToast'
import LayerList from '../components/LayerList.vue'
import KeyGrid from '../components/KeyGrid.vue'
import KeyInspector from '../components/KeyInspector.vue'
import ReviewDialog from '../components/ReviewDialog.vue'
import BootloaderDialog from '../components/BootloaderDialog.vue'

const { status, snapshot, layerState, init } = useDevice()
const { profile, init: initProfile } = useProfile()
const draft = useDraft()
const { settings, init: initSettings } = useSettings()
const { confirm } = useConfirm()
const { toast } = useToast()

void init()
void initProfile()
void initSettings()

const editingLayer = ref(0)
const selected = ref<{ row: number; col: number } | null>(null)
const showReview = ref(false)

watch(editingLayer, () => {
  selected.value = null
})

watch(profile, (value) => {
  if (value && selected.value === null) selected.value = { row: 0, col: 0 }
}, { once: true })

watch(draft.draftUid, () => {
  selected.value = { row: 0, col: 0 }
})

const stageEl = ref<HTMLElement | null>(null)
const cellSize = ref(76)

let observer: ResizeObserver | null = null
let resizeRaf = 0

function computeCellSize(el: HTMLElement): number {
  const cols = snapshot.value?.cols ?? 4
  const rows = snapshot.value?.rows ?? 4
  const gap = cols > 6 ? 6 : 10
  const rect = el.getBoundingClientRect()
  const cellW = (rect.width - (cols - 1) * gap) / cols
  const cellH = (rect.height - (rows - 1) * gap) / rows
  return Math.floor(Math.max(40, Math.min(120, Math.min(cellW, cellH))))
}

function attachStageObserver(el: HTMLElement | null): void {
  observer?.disconnect()
  observer = null
  if (!el || typeof ResizeObserver === 'undefined') return
  observer = new ResizeObserver(() => {
    if (resizeRaf) return
    resizeRaf = requestAnimationFrame(() => {
      resizeRaf = 0
      const next = computeCellSize(el)
      if (next !== cellSize.value) cellSize.value = next
    })
  })
  observer.observe(el)
}

watch(stageEl, (el) => attachStageObserver(el))

onBeforeUnmount(() => {
  if (resizeRaf) cancelAnimationFrame(resizeRaf)
  resizeRaf = 0
  observer?.disconnect()
  observer = null
})

const compact = computed(() => cellSize.value < 56)

const narrowRail = computed(() => (snapshot.value?.cols ?? 4) > 6)

function selectLayer(layer: number): void {
  editingLayer.value = layer
}

function selectKey(_layer: number, row: number, col: number): void {
  selected.value = { row, col }
}

const layersMeta = computed(() => profile.value?.layers ?? [])

const layerName = computed(() => layersMeta.value[editingLayer.value]?.name ?? `Layer ${editingLayer.value}`)
const layerColor = computed(() => layersMeta.value[editingLayer.value]?.color ?? 'var(--muted)')

const PALETTE = ['#7c8cff', '#2dd4bf', '#f5b84a', '#f472b6', '#60a5fa', '#a3e635', '#fb923c', '#c084fc', '#22d3ee', '#f87171']

const paletteOpen = ref(false)

function closePalette(): void {
  paletteOpen.value = false
}

function onGlobalKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape') closePalette()
}

onMounted(() => window.addEventListener('keydown', onGlobalKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onGlobalKeydown))

function pickColor(color: string): void {
  const layers = (profile.value?.layers ?? []).map((l, i) =>
    i === editingLayer.value ? { name: l.name, color } : l,
  )
  void useProfile().save({ layers })
  closePalette()
}

function renameLayer(event: Event): void {
  const name = (event.target as HTMLInputElement).value
  const layers = (profile.value?.layers ?? []).map((l, i) =>
    i === editingLayer.value ? { name, color: l.color } : l,
  )
  void useProfile().save({ layers })
}

const overrides = computed<Record<string, KeyEntry>>(() => {
  const out: Record<string, KeyEntry> = {}
  for (const [id, action] of draft.keyActions) {
    const [l, rc] = id.split(':')
    if (Number(l) !== editingLayer.value) continue
    const entry = draft.encodedEntries.get(id)
    out[rc] = entry ?? { raw: 0, qmk: '…', action }
  }
  return out
})

const modifiedKeys = computed<Set<string>>(() => {
  const out = new Set<string>()
  for (const [id] of draft.keyActions) {
    const [l, rc] = id.split(':')
    if (Number(l) === editingLayer.value) out.add(rc)
  }
  for (const [id] of draft.meta) {
    const [l, rc] = id.split(':')
    if (Number(l) === editingLayer.value) out.add(rc)
  }
  return out
})

const selectedCoord = computed(() =>
  selected.value ? `${selected.value.row},${selected.value.col}` : null,
)

const pendingCount = computed(() => draft.count.value)

function discard(): void {
  if (pendingCount.value > 0) {
    void confirm({
      title: 'Discard changes',
      message: `Discard ${pendingCount.value} pending change${pendingCount.value === 1 ? '' : 's'}? This cannot be undone.`,
      confirmLabel: 'Discard',
      danger: true,
    }).then((ok) => {
      if (ok) draft.discardAll()
    })
    return
  }
  draft.discardAll()
}

const menuOpen = ref(false)

function closeMenu(): void {
  menuOpen.value = false
}

function onGlobalKeydownMenu(e: KeyboardEvent): void {
  if (e.key === 'Escape') closeMenu()
}

onMounted(() => window.addEventListener('keydown', onGlobalKeydownMenu))
onBeforeUnmount(() => window.removeEventListener('keydown', onGlobalKeydownMenu))

function exportDateStamp(): string {
  return new Date().toISOString().slice(0, 10).replace(/-/g, '')
}

async function exportBackup(): Promise<void> {
  closeMenu()
  if (!isTauri()) {
    toast('Not available in browser preview')
    return
  }
  try {
    const { save } = await import('@tauri-apps/plugin-dialog')
    const path = await save({
      defaultPath: `${snapshot.value?.name ?? 'pad'}-${exportDateStamp()}.vil`,
      filters: [{ name: 'Vial backup', extensions: ['vil'] }],
    })
    if (!path) return
    await exportVil(path)
    toast(`Backup exported to ${path}`, 'success')
  } catch (err) {
    toast(`Export failed: ${err instanceof Error ? err.message : String(err)}`, 'error')
  }
}

async function importBackup(): Promise<void> {
  closeMenu()
  if (!isTauri()) {
    toast('Not available in browser preview')
    return
  }
  if (pendingCount.value > 0) return
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const picked = await open({
      multiple: false,
      filters: [{ name: 'Vial backup', extensions: ['vil'] }],
    })
    if (typeof picked !== 'string') return
    const ok = await confirm({
      title: 'Import backup',
      message: "Import will overwrite the pad's keymap, macros, tap-dances and combos. A backup of the current config is saved first.",
      confirmLabel: 'Import',
      danger: true,
    })
    if (!ok) return
    const report = await importVil(picked)
    if (report.verified && report.errors.length === 0) {
      toast(`Imported & verified ✓${report.backupPath ? ` · backup: ${report.backupPath}` : ''}`, 'success')
    } else {
      toast(`Import failed: ${report.errors.join('; ') || 'unverified'}`, 'error')
    }
  } catch (err) {
    toast(`Import failed: ${err instanceof Error ? err.message : String(err)}`, 'error')
  }
}

async function openBackupsFolder(): Promise<void> {
  closeMenu()
  if (!isTauri()) {
    toast('Not available in browser preview')
    return
  }
  try {
    const dir = await backupsDir()
    const { openPath } = await import('@tauri-apps/plugin-opener')
    await openPath(dir)
  } catch (err) {
    toast(`Could not open folder: ${err instanceof Error ? err.message : String(err)}`, 'error')
  }
}

const showBootloader = ref(false)

const rebootDisabledReason = computed(() => {
  if (status.value.state !== 'connected') return 'Not connected'
  if (pendingCount.value > 0) return 'Apply or discard pending changes first'
  if (!status.value.unlocked) return 'Unlock the keyboard first'
  return null
})

async function rebootToBootloader(): Promise<void> {
  closeMenu()
  if (rebootDisabledReason.value !== null) return
  const deviceName = status.value.deviceName ?? 'the keyboard'
  const ok = await confirm({
    title: `Reboot ${deviceName} to bootloader?`,
    message:
      'Padlet saves a backup (.vil) first. The keyboard stops working until you flash it with `./firmware/flash.sh <board>` (or replug it to cancel). Flashing resets its keymap — afterwards import the backup from ⋯ → Import.',
    confirmLabel: 'Reboot',
    danger: true,
  })
  if (ok) showBootloader.value = true
}
</script>

<template>
  <div class="cfg-view" :style="{ '--key-text-scale': settings.keyTextScale }">
    <div v-if="!snapshot" class="cfg-empty">
      <div class="empty-state">
        <div class="title">No keyboard connected</div>
        <div class="note">Plug in {{ status.deviceName ?? 'your keyboard' }} to configure it.</div>
      </div>
    </div>
    <template v-else>
      <div class="cfg-body">
        <LayerList
          :snapshot="snapshot"
          :profile="profile"
          :active="layerState.active"
          :selected="editingLayer"
          :narrow="narrowRail"
          @select="selectLayer"
        />
        <div class="cfg-center">
          <div class="cfg-layername">
            <div class="swatch-wrap">
              <button
                type="button"
                class="swatch"
                :style="{ background: layerColor }"
                aria-label="Layer color"
                @click="paletteOpen = !paletteOpen"
              ></button>
              <div v-if="paletteOpen" class="palette-pop" role="dialog" aria-label="Layer color palette">
                <button
                  v-for="c in PALETTE"
                  :key="c"
                  type="button"
                  class="swatch-item"
                  :style="{ background: c }"
                  :aria-label="`Color ${c}`"
                  @click="pickColor(c)"
                ></button>
                <label class="custom-color">
                  <span>Custom</span>
                  <input type="color" :value="layerColor" aria-label="Custom color" @change="pickColor(($event.target as HTMLInputElement).value)">
                </label>
              </div>
            </div>
            <input
              type="text"
              class="name-input"
              :value="layerName"
              aria-label="Layer name"
              @change="renameLayer"
            >
            <div class="menu-wrap">
              <button
                type="button"
                class="menu-btn"
                aria-label="Backup menu"
                aria-haspopup="menu"
                :aria-expanded="menuOpen"
                @click="menuOpen = !menuOpen"
              >
                <MoreHorizontal aria-hidden="true" />
              </button>
              <div v-if="menuOpen" class="menu-pop" role="menu">
                <button type="button" class="menu-item" role="menuitem" @click="exportBackup">Export backup (.vil)…</button>
                <button
                  type="button"
                  class="menu-item"
                  role="menuitem"
                  :disabled="pendingCount > 0"
                  :title="pendingCount > 0 ? 'Apply or discard pending changes first' : undefined"
                  @click="importBackup"
                >
                  Import backup (.vil)…
                </button>
                <button type="button" class="menu-item" role="menuitem" @click="openBackupsFolder">Open backups folder</button>
                <div class="menu-sep" role="separator"></div>
                <div class="menu-section">Firmware</div>
                <button
                  type="button"
                  class="menu-item"
                  role="menuitem"
                  :disabled="rebootDisabledReason !== null"
                  :title="rebootDisabledReason ?? undefined"
                  @click="rebootToBootloader"
                >
                  Reboot to bootloader…
                </button>
              </div>
            </div>
          </div>
          <div ref="stageEl" class="cfg-stage">
            <KeyGrid
              :snapshot="snapshot"
              :layer-mask="layerState.layerMask"
              :default-layer="layerState.defaultLayer"
              :view-layer="editingLayer"
              size="lg"
              :accent="layerColor"
              :cell-size="cellSize"
              show-coords
              :profile="profile"
              :overrides="overrides"
              :modified-keys="modifiedKeys"
              :selected="selectedCoord"
              :compact="compact"
              @select="selectKey"
            />
          </div>
        </div>
        <aside class="cfg-inspector">
          <div class="insp-head">Inspector</div>
          <KeyInspector v-if="selected" :layer="editingLayer" :row="selected.row" :col="selected.col" />
          <div v-else class="insp-empty">
            <MousePointerClick aria-hidden="true" />
            <p>Select a key on the grid to edit what it does.</p>
          </div>
        </aside>
      </div>
      <div class="bottombar">
        <span class="pending-count">
          <CircleDot aria-hidden="true" :class="pendingCount > 0 ? 'on' : ''" />
          {{ pendingCount }} pending change{{ pendingCount === 1 ? '' : 's' }}
        </span>
        <span class="grow"></span>
        <button type="button" class="btn" @click="discard">Discard</button>
        <button type="button" class="btn primary" :disabled="pendingCount === 0" @click="showReview = true">
          Review &amp; apply
        </button>
      </div>
    </template>
    <ReviewDialog v-if="showReview" @close="showReview = false" />
    <BootloaderDialog
      v-if="showBootloader"
      :device-name="status.deviceName ?? 'keyboard'"
      :board="(status.deviceName ?? 'keyboard').toLowerCase()"
      @close="showBootloader = false"
    />
  </div>
</template>

<style scoped>
.cfg-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.cfg-empty {
  flex: 1;
  display: grid;
  place-items: center;
}

.cfg-body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 16px;
  padding: 16px;
  overflow: hidden;
}

.cfg-center {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.cfg-layername {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 12px;
}

.swatch-wrap {
  position: relative;
}

.swatch {
  width: 20px;
  height: 20px;
  border-radius: 6px;
  border: 1px solid rgba(255, 255, 255, 0.18);
  cursor: pointer;
}

.palette-pop {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  width: 220px;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: var(--r2);
  padding: 10px;
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 6px;
  z-index: 30;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
}

.swatch-item {
  width: 26px;
  height: 26px;
  border-radius: 6px;
  border: 1px solid rgba(255, 255, 255, 0.18);
  cursor: pointer;
}

.custom-color {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 11px;
  color: var(--faint);
}

.custom-color input {
  width: 40px;
  height: 24px;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--surface);
}

.name-input {
  background: var(--surface-2);
  border: 1px solid var(--border);
  color: var(--text);
  font: inherit;
  font-size: 13px;
  padding: 5px 10px;
  border-radius: var(--r1);
  width: 150px;
}

.pending-count {
  display: inline-flex;
  align-items: center;
  gap: 7px;
}

.pending-count svg {
  width: 13px;
  height: 13px;
  color: var(--faint);
}

.pending-count svg.on {
  color: var(--accent);
}

.menu-wrap {
  position: relative;
  flex: none;
}

.menu-btn {
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--muted);
  border-radius: var(--r1);
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
}

.menu-btn:hover {
  color: var(--text);
}

.menu-btn svg {
  width: 16px;
  height: 16px;
}

.menu-pop {
  position: absolute;
  right: 0;
  top: calc(100% + 6px);
  width: 230px;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: var(--r2);
  padding: 5px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  z-index: 30;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
}

.menu-section {
  font-size: 9.5px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  color: var(--faint);
  padding: 7px 10px 3px;
}

.menu-sep {
  height: 1px;
  background: var(--border);
  margin: 4px 6px;
}

.menu-item {
  text-align: left;
  font-size: 12px;
  color: var(--text);
  padding: 7px 10px;
  border-radius: 6px;
}

.menu-item:hover:not(:disabled) {
  background: var(--surface-3);
}

.menu-item:disabled {
  color: var(--faint);
  cursor: default;
}

.cfg-stage {
  flex: 1;
  min-height: 0;
  display: grid;
  place-items: center;
  overflow: auto;
}

.cfg-inspector {
  width: 300px;
  flex: none;
  min-height: 0;
  background: var(--surface);
  border-left: 1px solid var(--border);
  display: flex;
  flex-direction: column;
}

.insp-head {
  flex: none;
  font-size: 10px;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: var(--faint);
  padding: 10px 14px 8px;
  border-bottom: 1px solid var(--border);
}

.insp-empty {
  padding: 22px 16px;
  color: var(--muted);
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 10px;
}

.insp-empty svg {
  width: 22px;
  height: 22px;
  color: var(--faint);
}

.insp-empty p {
  font-size: 12px;
  color: var(--faint);
}

.bottombar {
  display: flex;
  align-items: center;
  gap: 10px;
  border-top: 1px solid var(--border);
  padding: 10px 16px;
  background: var(--surface-2);
  font-size: 12px;
  color: var(--muted);
  flex: none;
}

.bottombar .grow {
  flex: 1;
}

.bottombar .btn:disabled {
  opacity: 0.5;
  cursor: default;
}
</style>
