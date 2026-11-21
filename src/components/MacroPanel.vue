<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowDown, ArrowUp, Trash2 } from '@lucide/vue'
import type { MacroStep, Mod } from '../lib/types'
import { useDevice } from '../composables/useDevice'
import { useProfile } from '../composables/useProfile'
import { useDraft } from '../composables/useDraft'
import { useMacroBudget } from '../composables/useMacroBudget'
import { effectiveMacros, referencedMacroIndices } from '../lib/macroSlots'
import { summarizeMacro, detectOs, friendlyKeyName } from '../lib/labels'
import KeyPicker from './KeyPicker.vue'
import ShortcutRecorder from './ShortcutRecorder.vue'

const props = defineProps<{ layer: number; row: number; col: number }>()

const { snapshot } = useDevice()
const { profile } = useProfile()
const draft = useDraft()
const budget = useMacroBudget()
const os = detectOs()

const id = computed(() => `${props.layer}:${props.row},${props.col}`)

const selectedSlot = ref<number | null>(null)
const picking = ref<{ kind: 'tap' | 'down' | 'up'; index: number | null } | null>(null)
const showRecorder = ref(false)
const nameModel = ref('')

watch(id, () => {
  const action = draft.keyActions.get(id.value) ?? snapshot.value?.keymap[props.layer]?.[props.row]?.[props.col]?.action ?? null
  selectedSlot.value = action && action.kind === 'macro' ? action.index : null
  picking.value = null
  showRecorder.value = false
  syncName()
}, { immediate: true })

watch(selectedSlot, () => {
  picking.value = null
  syncName()
})

function syncName(): void {
  nameModel.value = selectedSlot.value === null ? '' : profile.value?.macroNames[String(selectedSlot.value)] ?? ''
}

function saveName(): void {
  if (selectedSlot.value === null) return
  const key = String(selectedSlot.value)
  const next = { ...(profile.value?.macroNames ?? {}) }
  if (nameModel.value) next[key] = nameModel.value
  else delete next[key]
  void useProfile().save({ macroNames: next })
}

const allEffective = computed(() => {
  const snap = snapshot.value
  if (!snap) return []
  return effectiveMacros(snap, draft.macros)
})

const usedSlots = computed(() => {
  const snap = snapshot.value
  if (!snap) return new Set<number>()
  return referencedMacroIndices(snap, draft.keyActions)
})

function slotSummary(i: number): string {
  const name = profile.value?.macroNames[String(i)]
  if (name) return name
  const steps = allEffective.value[i] ?? []
  const s = summarizeMacro(steps, os)
  return s || (steps.length > 0 ? `${steps.length} step${steps.length === 1 ? '' : 's'}` : 'empty')
}

function pickSlot(i: number): void {
  selectedSlot.value = i
  draft.setKey(props.layer, props.row, props.col, { kind: 'macro', index: i })
}

const steps = computed<MacroStep[]>(() => {
  if (selectedSlot.value === null) return []
  return allEffective.value[selectedSlot.value] ?? []
})

function updateSteps(next: MacroStep[]): void {
  if (selectedSlot.value === null) return
  draft.setMacro(selectedSlot.value, next)
}

function moveStep(index: number, dir: -1 | 1): void {
  const target = index + dir
  if (target < 0 || target >= steps.value.length) return
  const next = [...steps.value]
  const [item] = next.splice(index, 1)
  next.splice(target, 0, item)
  updateSteps(next)
}

function deleteStep(index: number): void {
  updateSteps(steps.value.filter((_, i) => i !== index))
}

function onPickKey(code: string): void {
  if (!picking.value) return
  if (picking.value.index === null) {
    updateSteps([...steps.value, { type: picking.value.kind, code }])
  } else {
    const index = picking.value.index
    const next = steps.value.map((s, i) => (i === index ? ({ ...s, code } as MacroStep) : s))
    updateSteps(next)
  }
  picking.value = null
}

function onDelayInput(index: number, event: Event): void {
  const raw = Number((event.target as HTMLInputElement).value)
  const ms = Math.max(1, Math.min(10000, Number.isFinite(raw) ? Math.round(raw) : 1))
  updateSteps(steps.value.map((s, i) => (i === index ? { type: 'delay' as const, ms } : s)))
}

function onTextInput(index: number, event: Event): void {
  const value = (event.target as HTMLInputElement).value
  updateSteps(steps.value.map((s, i) => (i === index && s.type === 'text' ? { type: 'text' as const, text: value } : s)))
}

function modCode(m: Mod): string {
  return m === 'ctrl' ? 'KC_LCTRL' : m === 'shift' ? 'KC_LSHIFT' : m === 'alt' ? 'KC_LALT' : 'KC_LGUI'
}

function onRecord(mods: Mod[], code: string): void {
  const next: MacroStep[] = []
  for (const m of mods) next.push({ type: 'down', code: modCode(m) })
  next.push({ type: 'tap', code })
  for (const m of [...mods].reverse()) next.push({ type: 'up', code: modCode(m) })
  updateSteps(next)
  showRecorder.value = false
}

const budgetLine = computed(() => {
  const b = budget.value
  if (!b) return ''
  return `${b.used} / ${b.total} bytes used`
})

function stepLabel(step: MacroStep): string {
  if (step.type === 'text') return `Text`
  if (step.type === 'delay') return `Delay`
  const verb = step.type === 'tap' ? 'Tap' : step.type === 'down' ? 'Down' : 'Up'
  return verb
}
</script>

<template>
  <div class="panel on">
    <div class="slotgrid" role="radiogroup" aria-label="Macro slot">
      <button
        v-for="i in (snapshot?.macroCount ?? 0)"
        :key="i - 1"
        type="button"
        role="radio"
        class="slotbtn"
        :class="selectedSlot === i - 1 ? 'on' : ''"
        :aria-checked="selectedSlot === i - 1"
        @click="pickSlot(i - 1)"
      >
        <span class="slotid">M{{ i - 1 }}</span>
        <span class="slotname">{{ slotSummary(i - 1) }}</span>
        <span v-if="usedSlots.has(i - 1)" class="slot-badge">in use</span>
      </button>
    </div>

    <template v-if="selectedSlot !== null">
      <label class="name-row">
        <span class="sel-label">Macro name</span>
        <input
          type="text"
          class="ksearch"
          :value="nameModel"
          :aria-label="`Macro ${selectedSlot} name`"
          @change="nameModel = ($event.target as HTMLInputElement).value; saveName()"
        >
      </label>

      <div class="steplist">
        <div v-for="(step, i) in steps" :key="`${i}-${step.type}`" class="steprow">
          <span class="stp-label">{{ stepLabel(step) }}</span>
          <input
            v-if="step.type === 'text'"
            type="text"
            class="ksearch stp-input"
            :value="step.text"
            :aria-label="`Step ${i + 1} text`"
            @change="onTextInput(i, $event)"
          >
          <input
            v-else-if="step.type === 'delay'"
            type="number"
            class="ksearch stp-input stp-delay"
            :value="step.ms"
            min="1"
            max="10000"
            :aria-label="`Step ${i + 1} delay in ms`"
            @change="onDelayInput(i, $event)"
          >
          <button
            v-else
            type="button"
            class="stp-key"
            :aria-label="`Change key for step ${i + 1}`"
            @click="picking = { kind: step.type, index: i }"
          >
            {{ friendlyKeyName(step.code, os) }}
          </button>
          <span class="stp-actions">
            <button type="button" class="stpbtn" :disabled="i === 0" aria-label="Move step up" @click="moveStep(i, -1)">
              <ArrowUp aria-hidden="true" />
            </button>
            <button type="button" class="stpbtn" :disabled="i === steps.length - 1" aria-label="Move step down" @click="moveStep(i, 1)">
              <ArrowDown aria-hidden="true" />
            </button>
            <button type="button" class="stpbtn danger" aria-label="Delete step" @click="deleteStep(i)">
              <Trash2 aria-hidden="true" />
            </button>
          </span>
        </div>
        <div v-if="steps.length === 0" class="pnote">Empty macro — add steps below.</div>
      </div>

      <KeyPicker
        v-if="picking"
        class="pick-pop"
        compact
        :groups="['letter', 'number', 'function', 'navigation', 'editing', 'symbol', 'numpad', 'modifier', 'media', 'system', 'international']"
        :model-value="null"
        @select="onPickKey"
      />

      <div class="addrow">
        <button type="button" class="mini-btn" @click="picking = { kind: 'tap', index: null }">+ Tap key</button>
        <button type="button" class="mini-btn" @click="picking = { kind: 'down', index: null }">+ Hold key down</button>
        <button type="button" class="mini-btn" @click="picking = { kind: 'up', index: null }">+ Release key</button>
        <button type="button" class="mini-btn" @click="updateSteps([...steps, { type: 'text', text: '' }])">+ Type text</button>
        <button type="button" class="mini-btn" @click="updateSteps([...steps, { type: 'delay', ms: 50 }])">+ Delay</button>
      </div>

      <button type="button" class="mini-btn rec-toggle" @click="showRecorder = !showRecorder">
        {{ showRecorder ? 'Close recorder' : 'Record chord' }}
      </button>
      <ShortcutRecorder v-if="showRecorder" @record="onRecord" @cancel="showRecorder = false" />

      <div class="budget-line" :class="budget?.over ? 'over' : ''">
        Macro {{ selectedSlot }} · {{ budgetLine }}
      </div>
    </template>
    <div v-else class="pnote">Pick a macro slot to edit its steps.</div>
  </div>
</template>

<style scoped>
.slotgrid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 5px;
  max-height: 130px;
  overflow-y: auto;
  flex: none;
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

.pick-pop {
  flex: none;
  max-height: 200px;
}

.name-row {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.sel-label {
  font-size: 11px;
  color: var(--faint);
}

.steplist {
  display: flex;
  flex-direction: column;
  gap: 5px;
  max-height: 200px;
  overflow-y: auto;
}

.steprow {
  display: flex;
  align-items: center;
  gap: 6px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r1);
  padding: 5px 8px;
}

.stp-label {
  font-size: 11.5px;
  color: var(--text);
  flex: none;
  width: 44px;
}

.stp-input {
  padding: 3px 8px;
  font-size: 11.5px;
  flex: 1;
  min-width: 0;
}

.stp-delay {
  max-width: 90px;
}

.stp-key {
  font-family: var(--mono);
  font-size: 11px;
  color: var(--muted);
  border: 1px dashed var(--border);
  border-radius: 6px;
  padding: 2px 8px;
  flex: 1;
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stp-actions {
  display: flex;
  gap: 2px;
  flex: none;
}

.stpbtn {
  padding: 2px;
  color: var(--faint);
  border-radius: 4px;
}

.stpbtn:hover:not(:disabled) {
  color: var(--text);
}

.stpbtn:disabled {
  opacity: 0.3;
  cursor: default;
}

.stpbtn.danger:hover {
  color: var(--l9);
}

.stpbtn svg {
  width: 12px;
  height: 12px;
}

.addrow {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.mini-btn {
  border: 1px dashed var(--border);
  background: transparent;
  color: var(--muted);
  font-size: 11px;
  padding: 3px 9px;
  border-radius: var(--r1);
}

.rec-toggle {
  align-self: flex-start;
}

.budget-line {
  font-family: var(--mono);
  font-size: 10.5px;
  color: var(--faint);
}

.budget-line.over {
  color: var(--l9);
}
</style>
