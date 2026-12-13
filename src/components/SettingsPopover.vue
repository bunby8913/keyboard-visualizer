<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { RefreshCw } from '@lucide/vue'
import { useSettings } from '../composables/useSettings'
import { listOpenWindows } from '../lib/api'
import type { HudShowMode, OpenWindows } from '../lib/types'
import Keycap from './Keycap.vue'

const emit = defineEmits<{ close: [] }>()

const { settings, update } = useSettings()

const rootEl = ref<HTMLElement | null>(null)
const firstSlider = ref<HTMLInputElement | null>(null)

const keyPct = computed(() => Math.round(settings.value.keyTextScale * 100))
const hudPct = computed(() => Math.round(settings.value.hudTextScale * 100))
const showAppEditor = computed(() => settings.value.hudShowMode !== 'always')

const openWindows = ref<OpenWindows | null>(null)
const newApp = ref('')
const pickedWindow = ref('')

const windowChoices = computed(() => {
  const existing = new Set(settings.value.hudApps.map((a) => a.toLowerCase()))
  const seen = new Set<string>()
  const out: string[] = []
  for (const win of openWindows.value?.windows ?? []) {
    const cls = win.appClass
    if (!cls || seen.has(cls.toLowerCase()) || existing.has(cls.toLowerCase())) continue
    seen.add(cls.toLowerCase())
    out.push(cls)
  }
  return out
})

function setKeyPct(event: Event): void {
  update({ keyTextScale: Number((event.target as HTMLInputElement).value) / 100 })
}

function setHudPct(event: Event): void {
  update({ hudTextScale: Number((event.target as HTMLInputElement).value) / 100 })
}

function setHudKeySize(event: Event): void {
  update({ hudKeySize: Number((event.target as HTMLInputElement).value) })
}

function setKeyPressAnimation(event: Event): void {
  update({ keyPressAnimation: (event.target as HTMLInputElement).checked })
}

function setKeySounds(event: Event): void {
  update({ keySounds: (event.target as HTMLInputElement).checked })
}

function setKeySoundVolume(event: Event): void {
  const value = Math.round(Number((event.target as HTMLInputElement).value))
  update({ keySoundVolume: Math.min(100, Math.max(0, value)) })
}

function setHudShowMode(event: Event): void {
  update({ hudShowMode: (event.target as HTMLSelectElement).value as HudShowMode })
}

function addApp(raw: string): void {
  const name = raw.trim()
  if (!name) return
  const lower = name.toLowerCase()
  if (settings.value.hudApps.some((a) => a.toLowerCase() === lower)) return
  update({ hudApps: [...settings.value.hudApps, name] })
}

function removeApp(name: string): void {
  update({ hudApps: settings.value.hudApps.filter((a) => a !== name) })
}

function addNewApp(): void {
  addApp(newApp.value)
  newApp.value = ''
}

function pickWindow(): void {
  const cls = pickedWindow.value
  pickedWindow.value = ''
  addApp(cls)
}

function refreshWindows(): void {
  void listOpenWindows().then((res) => {
    openWindows.value = res
  })
}

function resetDefaults(): void {
  update({ keyTextScale: 1, hudTextScale: 1, hudKeySize: 54, keyPressAnimation: true, keySounds: false, keySoundVolume: 35, hudShowMode: 'always', hudApps: [] })
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
    return
  }
  if (e.key === 'Tab') {
    const focusables = rootEl.value?.querySelectorAll<HTMLElement>('input:not(:disabled), button:not(:disabled), select:not(:disabled)')
    if (!focusables || focusables.length === 0) return
    e.preventDefault()
    const list = Array.from(focusables)
    const idx = list.indexOf(document.activeElement as HTMLElement)
    const next = e.shiftKey ? (idx <= 0 ? list.length - 1 : idx - 1) : (idx === list.length - 1 ? 0 : idx + 1)
    list[next]?.focus()
  }
}

function onDocPointer(e: PointerEvent): void {
  const target = e.target as HTMLElement
  if (rootEl.value?.contains(target)) return
  if (target.closest('[aria-label="Display settings"]')) return
  emit('close')
}

onMounted(() => {
  document.addEventListener('keydown', onKeydown, true)
  document.addEventListener('pointerdown', onDocPointer, true)
  firstSlider.value?.focus()
  refreshWindows()
})

onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKeydown, true)
  document.removeEventListener('pointerdown', onDocPointer, true)
})
</script>

<template>
  <div ref="rootEl" class="spop" role="dialog" aria-label="Display settings">
    <div class="spop-title">Display</div>

    <label class="spop-row">
      <span class="spop-label">Key text size</span>
      <input
        ref="firstSlider"
        type="range"
        min="80"
        max="200"
        step="10"
        :value="keyPct"
        aria-label="Key text size"
        @input="setKeyPct"
      >
      <span class="spop-value">{{ keyPct }} %</span>
    </label>

    <label class="spop-row">
      <span class="spop-label">HUD text size</span>
      <input
        type="range"
        min="80"
        max="200"
        step="10"
        :value="hudPct"
        aria-label="HUD text size"
        @input="setHudPct"
      >
      <span class="spop-value">{{ hudPct }} %</span>
    </label>

    <label class="spop-row">
      <span class="spop-label">HUD key size</span>
      <input
        type="range"
        min="40"
        max="96"
        step="2"
        :value="settings.hudKeySize"
        aria-label="HUD key size"
        @input="setHudKeySize"
      >
      <span class="spop-value">{{ settings.hudKeySize }} px</span>
    </label>

    <div class="spop-toggle">
      <span class="spop-label">Key press animation</span>
      <input
        type="checkbox"
        role="switch"
        class="spop-switch"
        :checked="settings.keyPressAnimation"
        aria-label="Key press animation"
        @change="setKeyPressAnimation"
      >
    </div>

    <div class="spop-toggle">
      <span class="spop-label">Key sounds</span>
      <input
        type="checkbox"
        role="switch"
        class="spop-switch"
        :checked="settings.keySounds"
        aria-label="Key sounds"
        @change="setKeySounds"
      >
    </div>

    <label class="spop-row">
      <span class="spop-label">Key sound volume</span>
      <input
        type="range"
        min="0"
        max="100"
        step="1"
        :value="settings.keySoundVolume"
        :disabled="!settings.keySounds"
        aria-label="Key sound volume"
        :aria-valuetext="`${settings.keySoundVolume} percent`"
        @input="setKeySoundVolume"
      >
      <span class="spop-value">{{ settings.keySoundVolume }} %</span>
    </label>

    <div class="spop-section">
      <span class="spop-label">HUD visibility</span>
      <label class="spop-select-row">
        <span class="spop-label">Show HUD</span>
        <select :value="settings.hudShowMode" aria-label="Show HUD" @change="setHudShowMode">
          <option value="always">Always</option>
          <option value="appFocused">When an app is focused</option>
          <option value="appVisible">When an app is visible on screen</option>
        </select>
      </label>

      <template v-if="showAppEditor">
        <div v-if="settings.hudApps.length > 0" class="spop-chips">
          <span v-for="app in settings.hudApps" :key="app.toLowerCase()" class="spop-chip">
            {{ app }}
            <button type="button" class="spop-chip-x" :aria-label="`Remove ${app}`" @click="removeApp(app)">×</button>
          </span>
        </div>

        <div class="spop-add">
          <input
            v-model="newApp"
            type="text"
            class="spop-text"
            placeholder="Window class"
            aria-label="Add app by window class"
            @keydown.enter.prevent="addNewApp"
          >
          <button type="button" class="btn" @click="addNewApp">Add</button>
        </div>

        <div class="spop-help">Matches the window class, e.g. blender, godot.</div>

        <div v-if="openWindows?.backend === 'unsupported'" class="spop-help">
          Auto-show needs Hyprland or X11; the HUD will stay visible.
        </div>
        <div v-else-if="openWindows" class="spop-add">
          <select
            v-model="pickedWindow"
            aria-label="Add from open windows"
            @change="pickWindow"
          >
            <option value="">Add from open windows…</option>
            <option v-for="cls in windowChoices" :key="cls" :value="cls">{{ cls }}</option>
          </select>
          <button type="button" class="btn spop-refresh" aria-label="Refresh open windows" @click="refreshWindows">
            <RefreshCw aria-hidden="true" :size="12" />
          </button>
        </div>
      </template>
    </div>

    <div class="spop-preview">
      <span class="spop-label">Preview</span>
      <div
        class="spop-cap"
        :style="{ '--key-text-scale': settings.keyTextScale }"
      >
        <Keycap
          :description="{ kind: 'key', label: 'Esc', sub: '', icon: null }"
          coord="0,0"
        />
      </div>
    </div>

    <div class="spop-foot">
      <button type="button" class="btn" @click="resetDefaults">Reset to defaults</button>
    </div>
  </div>
</template>

<style scoped>
.spop {
  position: absolute;
  right: 0;
  top: calc(100% + 6px);
  width: min(320px, calc(100vw - 24px));
  max-height: calc(100vh - 80px);
  overflow-y: auto;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: var(--r2);
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  z-index: 40;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
}

.spop-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
}

.spop-row {
  display: grid;
  grid-template-columns: 92px 1fr 52px;
  align-items: center;
  gap: 8px;
}

.spop-label {
  font-size: 11.5px;
  color: var(--muted);
}

.spop-value {
  font-family: var(--mono);
  font-size: 11px;
  color: var(--text);
  text-align: right;
}

input[type='range'] {
  width: 100%;
  min-width: 0;
  accent-color: var(--accent);
}

input[type='range']:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.spop-toggle {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.spop-switch {
  appearance: none;
  position: relative;
  width: 32px;
  height: 18px;
  flex: none;
  border-radius: 9px;
  background: var(--border);
  cursor: pointer;
  transition: background 0.15s ease;
}

.spop-switch::after {
  content: '';
  position: absolute;
  top: 2px;
  left: 2px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: var(--text);
  transition: transform 0.15s ease;
}

.spop-switch:checked {
  background: var(--accent);
}

.spop-switch:checked::after {
  transform: translateX(14px);
}

.spop-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  border-top: 1px solid var(--border);
  padding-top: 10px;
}

.spop-select-row {
  display: grid;
  grid-template-columns: 92px 1fr;
  align-items: center;
  gap: 8px;
}

select {
  width: 100%;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r1);
  color: var(--text);
  font-size: 11.5px;
  padding: 5px 8px;
}

.spop-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.spop-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 999px;
  padding: 2px 4px 2px 8px;
  font-size: 11px;
  color: var(--text);
}

.spop-chip-x {
  display: grid;
  place-items: center;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  font-size: 12px;
  line-height: 1;
  color: var(--muted);
  cursor: pointer;
}

.spop-chip-x:hover {
  color: var(--text);
  background: var(--surface-3);
}

.spop-add {
  display: flex;
  align-items: center;
  gap: 6px;
}

.spop-add select,
.spop-text {
  flex: 1;
  min-width: 0;
}

.spop-text {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r1);
  color: var(--text);
  font-size: 11.5px;
  padding: 5px 8px;
}

.spop-text::placeholder {
  color: var(--faint);
}

.spop-refresh {
  display: grid;
  place-items: center;
  flex: none;
  padding: 6px 8px;
}

.spop-help {
  font-size: 11px;
  color: var(--muted);
}

.spop-preview {
  display: flex;
  align-items: center;
  gap: 12px;
  border-top: 1px solid var(--border);
  padding-top: 10px;
}

.spop-cap {
  width: 92px;
  height: 92px;
  display: grid;
  flex: none;
}

.spop-foot {
  display: flex;
  justify-content: flex-end;
}

@media (max-width: 360px) {
  .spop {
    padding: 10px;
  }

  .spop-row {
    grid-template-columns: 76px minmax(0, 1fr) 44px;
    gap: 6px;
  }

  .spop-select-row {
    grid-template-columns: 76px minmax(0, 1fr);
    gap: 6px;
  }
}
</style>
