<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useSettings } from '../composables/useSettings'
import Keycap from './Keycap.vue'

const emit = defineEmits<{ close: [] }>()

const { settings, update } = useSettings()

const rootEl = ref<HTMLElement | null>(null)
const firstSlider = ref<HTMLInputElement | null>(null)

const keyPct = computed(() => Math.round(settings.value.keyTextScale * 100))
const hudPct = computed(() => Math.round(settings.value.hudTextScale * 100))

function setKeyPct(event: Event): void {
  update({ keyTextScale: Number((event.target as HTMLInputElement).value) / 100 })
}

function setHudPct(event: Event): void {
  update({ hudTextScale: Number((event.target as HTMLInputElement).value) / 100 })
}

function setHudKeySize(event: Event): void {
  update({ hudKeySize: Number((event.target as HTMLInputElement).value) })
}

function resetDefaults(): void {
  update({ keyTextScale: 1, hudTextScale: 1, hudKeySize: 54 })
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
    return
  }
  if (e.key === 'Tab') {
    const focusables = rootEl.value?.querySelectorAll<HTMLInputElement>('input, button')
    if (!focusables || focusables.length === 0) return
    e.preventDefault()
    const list = Array.from(focusables)
    const idx = list.indexOf(document.activeElement as HTMLInputElement)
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
  width: 300px;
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
  accent-color: var(--accent);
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
</style>
