<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Action, LayerOp } from '../lib/types'
import { friendlyKeyName, detectOs } from '../lib/labels'
import KeyPicker from './KeyPicker.vue'
import ShortcutRecorder from './ShortcutRecorder.vue'

const props = withDefaults(
  defineProps<{ modelValue?: Action | null; label?: string; layerCount?: number }>(),
  { modelValue: null, label: 'Action', layerCount: 10 },
)

const emit = defineEmits<{ select: [action: Action] }>()

const os = detectOs()

type Mode = 'key' | 'shortcut' | 'layer' | 'none'

const MODES: { id: Mode; label: string }[] = [
  { id: 'key', label: 'Key' },
  { id: 'shortcut', label: 'Shortcut' },
  { id: 'layer', label: 'Layer' },
  { id: 'none', label: 'None' },
]

const mode = ref<Mode | null>(null)
const layerOp = ref<LayerOp>('MO')
const targetLayer = ref(1)

function modeOf(action: Action | null): Mode | null {
  if (!action) return null
  if (action.kind === 'key') return 'key'
  if (action.kind === 'shortcut' || action.kind === 'modTap' || action.kind === 'oneShotMod') return 'shortcut'
  if (action.kind === 'layer' || action.kind === 'layerTap' || action.kind === 'layerMod') return 'layer'
  if (action.kind === 'none') return 'none'
  return null
}

watch(() => props.modelValue, (action) => {
  mode.value = modeOf(action)
  if (action && action.kind === 'layer') {
    if (action.op === 'MO' || action.op === 'TG' || action.op === 'TO') layerOp.value = action.op
    targetLayer.value = action.layer
  }
}, { immediate: true })

function setMode(m: Mode): void {
  mode.value = m
  if (m === 'none') emit('select', { kind: 'none' })
}

function pickKey(code: string): void {
  emit('select', { kind: 'key', code })
}

function onRecord(mods: import('../lib/types').Mod[], code: string): void {
  if (mods.length === 0) {
    emit('select', { kind: 'key', code })
    return
  }
  emit('select', { kind: 'shortcut', mods: { mods: [...mods], right: false }, code })
}

function commitLayer(): void {
  emit('select', { kind: 'layer', op: layerOp.value, layer: targetLayer.value })
}

const summary = computed(() => {
  const action = props.modelValue
  if (!action) return 'not set'
  switch (action.kind) {
    case 'key':
      return friendlyKeyName(action.code, os)
    case 'shortcut':
    case 'modTap': {
      const names: Record<string, string> = { ctrl: os === 'mac' ? '⌃' : 'Ctrl', alt: os === 'mac' ? '⌥' : 'Alt', shift: os === 'mac' ? '⇧' : 'Shift', gui: os === 'mac' ? '⌘' : 'Super' }
      return `${action.mods.mods.map((m) => names[m]).join('')}${friendlyKeyName(action.code, os)}`
    }
    case 'layer':
      return `${action.op}(${action.layer})`
    case 'layerTap':
      return `LT(${action.layer},${action.code})`
    case 'layerMod':
      return `LM(${action.layer})`
    case 'none':
      return 'none'
    default:
      return action.kind
  }
})
</script>

<template>
  <div class="apicker">
    <div class="apick-head">
      <span class="apick-label">{{ label }}</span>
      <span class="apick-summary mono">{{ summary }}</span>
    </div>
    <div class="apick-modes" role="radiogroup" :aria-label="`${label} type`">
      <button
        v-for="m in MODES"
        :key="m.id"
        type="button"
        role="radio"
        class="chip-btn"
        :class="mode === m.id ? 'on' : ''"
        :aria-checked="mode === m.id"
        @click="setMode(m.id)"
      >
        {{ m.label }}
      </button>
    </div>
    <KeyPicker v-if="mode === 'key'" compact :model-value="modelValue && modelValue.kind === 'key' ? modelValue.code : null" @select="pickKey" />
    <ShortcutRecorder v-else-if="mode === 'shortcut'" @record="onRecord" @cancel="() => {}" />
    <div v-else-if="mode === 'layer'" class="apick-layer">
      <div class="modrow">
        <button
          v-for="op in (['MO', 'TG', 'TO'] as const)"
          :key="op"
          type="button"
          class="chip-btn"
          :class="layerOp === op ? 'on' : ''"
          :aria-pressed="layerOp === op"
          @click="layerOp = op; commitLayer()"
        >
          {{ op }}
        </button>
      </div>
      <select :value="targetLayer" aria-label="Target layer" @change="targetLayer = Number(($event.target as HTMLSelectElement).value); commitLayer()">
        <option v-for="i in props.layerCount" :key="i - 1" :value="i - 1">L{{ i - 1 }}</option>
      </select>
    </div>
  </div>
</template>

<style scoped>
.apicker {
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

.apick-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}

.apick-label {
  font-size: 11px;
  color: var(--faint);
}

.apick-summary {
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.apick-modes,
.modrow {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.apick-layer {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

select {
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--text);
  font: inherit;
  font-size: 12px;
  padding: 5px 8px;
  border-radius: var(--r1);
}
</style>
