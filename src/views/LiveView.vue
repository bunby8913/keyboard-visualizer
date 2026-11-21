<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useDevice } from '../composables/useDevice'
import { useProfile } from '../composables/useProfile'
import { useDraft } from '../composables/useDraft'
import { useSettings } from '../composables/useSettings'
import { resolveKey } from '../lib/keymap'
import { describeAction, detectOs } from '../lib/labels'
import LayerList from '../components/LayerList.vue'
import KeyGrid from '../components/KeyGrid.vue'
import PermissionSheet from '../components/PermissionSheet.vue'
import EmptyState from '../components/EmptyState.vue'

const { status, snapshot, layerState, pressed, lastPressed, init, resetLayer } = useDevice()
const { profile, init: initProfile } = useProfile()
const draft = useDraft()
const { settings, init: initSettings } = useSettings()

void init()
void initProfile()
void initSettings()

const previewLayer = ref<number | null>(null)

watch(draft.draftUid, () => {
  previewLayer.value = null
})

const active = computed(() => layerState.value.active)

const displayed = computed(() => previewLayer.value ?? active.value)

watch(
  displayed,
  (layer) => {
    const color = profile.value?.layers[layer]?.color
    if (color) document.documentElement.style.setProperty('--accent', color)
  },
  { immediate: true },
)

const nonEmptyLayers = computed<Set<number>>(() => {
  const set = new Set<number>()
  const snap = snapshot.value
  if (!snap) return set
  for (let l = 0; l < snap.layerCount; l++) {
    for (const row of snap.keymap[l]) {
      for (const entry of row) {
        if (entry.action.kind !== 'none' && entry.action.kind !== 'transparent') {
          set.add(l)
          break
        }
      }
      if (set.has(l)) break
    }
  }
  return set
})

const layers = computed(() => {
  const count = snapshot.value?.layerCount ?? 0
  const out: { layer: number; name: string; color: string }[] = []
  for (let l = 0; l < count; l++) {
    out.push({
      layer: l,
      name: profile.value?.layers[l]?.name ?? `Layer ${l}`,
      color: profile.value?.layers[l]?.color ?? 'var(--muted)',
    })
  }
  return out
})

const visibleLayers = computed(() =>
  layers.value.filter(
    (l) => nonEmptyLayers.value.has(l.layer) || l.layer === active.value || l.layer === previewLayer.value,
  ),
)

function selectLayer(layer: number): void {
  previewLayer.value = layer === active.value ? null : layer
}

function backToLive(): void {
  previewLayer.value = null
}

async function onReset(): Promise<void> {
  previewLayer.value = null
  await resetLayer()
}

const layerMask = computed(() => layerState.value.layerMask)
const defaultLayer = computed(() => layerState.value.defaultLayer)

const accent = computed(() => profile.value?.layers[displayed.value]?.color ?? null)

const layerName = computed(() => layers.value[displayed.value]?.name ?? `Layer ${displayed.value}`)

const lastKeyText = computed(() => {  const snap = snapshot.value
  const coord = lastPressed.value
  if (!snap || !coord) return null
  const [r, c] = coord.split(',').map(Number)
  const resolved = resolveKey(snap, layerMask.value, defaultLayer.value, displayed.value, r, c)
  if (!resolved) return coord
  const desc = describeAction(resolved.entry, {
    os: detectOs(),
    snapshot: snap,
    profile: profile.value,
    layer: displayed.value,
    row: r,
    col: c,
  })
  return `${coord} ${desc.label}`
})

const stageEl = ref<HTMLElement | null>(null)
const cellSize = ref(92)

let observer: ResizeObserver | null = null
let resizeRaf = 0

function computeCellSize(el: HTMLElement): number {
  const cols = snapshot.value?.cols ?? 4
  const rows = snapshot.value?.rows ?? 4
  const gap = cols > 6 ? 6 : 10
  const rect = el.getBoundingClientRect()
  const cellW = (rect.width - (cols - 1) * gap) / cols
  const cellH = (rect.height - (rows - 1) * gap) / rows
  return Math.floor(Math.max(44, Math.min(132, Math.min(cellW, cellH))))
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

const plugText = computed(() => `Plug in ${status.value.deviceName ?? 'your keyboard'}…`)
</script>

<template>
  <div class="live-view" :style="{ '--key-text-scale': settings.keyTextScale }">
    <div v-if="status.state === 'permissionDenied'" class="center-wrap">
      <PermissionSheet />
    </div>
    <div v-else-if="status.state === 'error'" class="center-wrap">
      <EmptyState title="Connection error" :note="status.message ?? 'The pad could not be opened.'" />
    </div>
    <div v-else-if="!snapshot" class="center-wrap">
      <EmptyState :title="plugText" note="Padlet is waiting for a Vial device to appear." />
    </div>
    <template v-else>
      <div class="live-body">
        <LayerList
          :snapshot="snapshot"
          :profile="profile"
          :active="active"
          :selected="displayed"
          @select="selectLayer"
        />
        <div class="live-main">
          <div class="ltabs-row">
            <div class="ltabs" role="tablist" aria-label="Layer preview">
              <button
                v-for="l in visibleLayers"
                :key="l.layer"
                type="button"
                role="tab"
                class="ltab"
                :class="l.layer === displayed ? 'on' : ''"
                :aria-selected="l.layer === displayed"
                @click="selectLayer(l.layer)"
              >
                <i class="ldot" :style="{ background: l.color }" aria-hidden="true"></i>
                L{{ l.layer }} {{ l.name }}
              </button>
            </div>
            <button v-if="active !== 0 && layerState.source !== 'firmware'" type="button" class="btn" @click="onReset">Reset to Base</button>
          </div>
          <div v-if="previewLayer !== null && previewLayer !== active" class="preview-banner">
            Previewing L{{ previewLayer }} ·
            <button type="button" class="linklike" @click="backToLive">back to live</button>
          </div>
          <div ref="stageEl" class="stage">
            <Transition name="crossfade">
              <div :key="displayed" class="stage-panel">
                <KeyGrid
                  :snapshot="snapshot"
                  :layer-mask="layerMask"
                  :default-layer="defaultLayer"
                  :view-layer="displayed"
                  size="lg"
                  :accent="accent"
                  :cell-size="cellSize"
                  show-coords
                  :profile="profile"
                  :pressed-keys="pressed"
                  :compact="compact"
                  @select="selectLayer"
                />
              </div>
            </Transition>
          </div>
        </div>
      </div>
      <div class="statusstrip">
        Layer: <b>{{ layerName }} (L{{ displayed }})</b> · source: {{ layerState.source }} ·
        <template v-if="lastKeyText"> last key {{ lastKeyText }}</template>
        <template v-else-if="!status.unlocked"> unlock to see key presses</template>
      </div>
    </template>
  </div>
</template>

<style scoped>
.live-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.center-wrap {
  flex: 1;
  min-height: 0;
  display: grid;
  place-items: center;
  padding: 30px;
}

.live-body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 18px;
  padding: 16px;
}

.live-main {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.ltabs-row {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 10px;
}

.ltabs {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}

.preview-banner {
  flex: none;
  font-size: 12px;
  color: var(--l2);
  margin-bottom: 10px;
}

.linklike {
  color: var(--text);
  text-decoration: underline;
  font-size: 12px;
  padding: 0;
}

.stage {
  flex: 1;
  min-height: 0;
  position: relative;
  display: grid;
  place-items: center;
}

.stage-panel {
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
}
</style>
