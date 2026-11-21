<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Action } from '../lib/types'
import { useDevice } from '../composables/useDevice'
import { useDraft } from '../composables/useDraft'
import { describeAction, detectOs } from '../lib/labels'
import { referencedTapDanceIndices } from '../lib/macroSlots'
import ActionPicker from './ActionPicker.vue'

const props = defineProps<{ layer: number; row: number; col: number }>()

const { snapshot } = useDevice()
const draft = useDraft()
const os = detectOs()

const id = computed(() => `${props.layer}:${props.row},${props.col}`)

const selectedSlot = ref<number | null>(null)
const touched = ref(false)

const onTap = ref<Action>({ kind: 'none' })
const onHold = ref<Action>({ kind: 'none' })
const onDoubleTap = ref<Action>({ kind: 'none' })
const onTapHold = ref<Action>({ kind: 'none' })
const term = ref(200)

watch(id, () => {
  const action = draft.keyActions.get(id.value) ?? snapshot.value?.keymap[props.layer]?.[props.row]?.[props.col]?.action ?? null
  selectedSlot.value = action && action.kind === 'tapDance' ? action.index : null
  touched.value = false
}, { immediate: true })

watch(selectedSlot, () => {
  touched.value = false
  if (selectedSlot.value === null) return
  const td = snapshot.value?.tapDances[selectedSlot.value]
  onTap.value = td?.onTap.action ?? { kind: 'none' }
  onHold.value = td?.onHold.action ?? { kind: 'none' }
  onDoubleTap.value = td?.onDoubleTap.action ?? { kind: 'none' }
  onTapHold.value = td?.onTapHold.action ?? { kind: 'none' }
  term.value = td?.tappingTerm ?? 200
})

function pickSlot(i: number): void {
  selectedSlot.value = i
  draft.setKey(props.layer, props.row, props.col, { kind: 'tapDance', index: i })
}

function commit(): void {
  if (selectedSlot.value === null || !touched.value) return
  draft.setTapDance(selectedSlot.value, {
    onTap: onTap.value,
    onHold: onHold.value,
    onDoubleTap: onDoubleTap.value,
    onTapHold: onTapHold.value,
    tappingTerm: term.value,
  })
}

function setAction(which: 'onTap' | 'onHold' | 'onDoubleTap' | 'onTapHold', action: Action): void {
  if (which === 'onTap') onTap.value = action
  else if (which === 'onHold') onHold.value = action
  else if (which === 'onDoubleTap') onDoubleTap.value = action
  else onTapHold.value = action
  touched.value = true
  commit()
}

function onTerm(event: Event): void {
  const raw = Number((event.target as HTMLInputElement).value)
  term.value = Math.max(100, Math.min(1000, Number.isFinite(raw) ? Math.round(raw) : 200))
  touched.value = true
  commit()
}

const usedSlots = computed(() => {
  const snap = snapshot.value
  if (!snap) return new Set<number>()
  return referencedTapDanceIndices(snap, draft.keyActions)
})

function slotSummary(i: number): string {
  const td = snapshot.value?.tapDances[i]
  if (!td) return '—'
  const d = describeAction(td.onTap, { os, snapshot: snapshot.value, profile: null, layer: -1, row: 0, col: 0 })
  return d.label === '—' ? 'empty' : d.label
}

const ROWS: { key: 'onTap' | 'onHold' | 'onDoubleTap' | 'onTapHold'; label: string }[] = [
  { key: 'onTap', label: 'Tap' },
  { key: 'onHold', label: 'Hold' },
  { key: 'onDoubleTap', label: 'Double-tap' },
  { key: 'onTapHold', label: 'Tap-then-hold' },
]
</script>

<template>
  <div class="panel on">
    <div class="slotgrid" role="radiogroup" aria-label="Tap-dance slot">
      <button
        v-for="i in (snapshot?.tapDances.length ?? 0)"
        :key="i - 1"
        type="button"
        role="radio"
        class="slotbtn"
        :class="selectedSlot === i - 1 ? 'on' : ''"
        :aria-checked="selectedSlot === i - 1"
        @click="pickSlot(i - 1)"
      >
        <span class="slotid">TD{{ i - 1 }}</span>
        <span class="slotname">{{ slotSummary(i - 1) }}</span>
        <span v-if="usedSlots.has(i - 1)" class="slot-badge">in use</span>
      </button>
    </div>

    <template v-if="selectedSlot !== null">
      <ActionPicker
        v-for="row in ROWS"
        :key="row.key"
        :label="row.label"
        :layer-count="snapshot?.layerCount ?? 10"
        :model-value="row.key === 'onTap' ? onTap : row.key === 'onHold' ? onHold : row.key === 'onDoubleTap' ? onDoubleTap : onTapHold"
        @select="(action) => setAction(row.key, action)"
      />
      <label class="term-row">
        <span class="sel-label">Tapping term</span>
        <input
          type="number"
          class="ksearch term-input"
          :value="term"
          min="100"
          max="1000"
          :aria-label="`Tapping term in ms for tap-dance ${selectedSlot}`"
          @change="onTerm"
        >
        <span class="sel-label">ms</span>
      </label>
      <div class="pnote">Changes apply on Write.</div>
    </template>
    <div v-else class="pnote">Pick a tap-dance slot to edit.</div>
  </div>
</template>

<style scoped>
.slotgrid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 5px;
  max-height: 120px;
  overflow-y: auto;
}

.slotbtn {
  display: flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--muted);
  border-radius: 6px;
  padding: 4px 8px;
  font-size: 11px;
  text-align: left;
  min-width: 0;
}

.slotbtn.on {
  border-color: var(--accent);
  color: var(--text);
  background: var(--surface-3);
}

.slotid {
  font-family: var(--mono);
  flex: none;
}

.slotname {
  flex: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.slot-badge {
  font-size: 8.5px;
  letter-spacing: 0.06em;
  color: var(--l2);
  border: 1px solid var(--l2);
  border-radius: 4px;
  padding: 0 3px;
  flex: none;
}

.term-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.sel-label {
  font-size: 11px;
  color: var(--faint);
  flex: none;
}

.term-input {
  max-width: 90px;
  padding: 4px 8px;
  font-size: 12px;
}
</style>
