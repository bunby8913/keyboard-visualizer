<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Action, MacroStep } from '../lib/types'
import { useDevice } from '../composables/useDevice'
import { useDraft } from '../composables/useDraft'
import { useMacroBudget } from '../composables/useMacroBudget'
import { pickTextMacroSlot } from '../lib/macroSlots'

const props = defineProps<{ layer: number; row: number; col: number }>()

const { status, snapshot } = useDevice()
const draft = useDraft()
const budget = useMacroBudget()

const id = computed(() => `${props.layer}:${props.row},${props.col}`)

const currentAction = computed<Action | null>(() => {
  const draftAction = draft.keyActions.get(id.value)
  if (draftAction) return draftAction
  const entry = snapshot.value?.keymap[props.layer]?.[props.row]?.[props.col]
  return entry?.action ?? null
})

const text = ref('')
const error = ref<string | null>(null)

watch(id, () => {
  error.value = null
  const action = currentAction.value
  if (action && action.kind === 'macro') {
    const steps = snapshot.value?.macros[action.index] ?? []
    const onlyText = steps.length > 0 && steps.every((s) => s.type === 'text')
    const joined = onlyText ? steps.map((s) => (s as { type: 'text'; text: string }).text).join('\n') : ''
    text.value = joined
  } else {
    text.value = ''
  }
}, { immediate: true })

function buildSteps(value: string): MacroStep[] {
  const parts = value.split('\n')
  const steps: MacroStep[] = []
  parts.forEach((part, i) => {
    if (part.length > 0) steps.push({ type: 'text', text: part })
    if (i < parts.length - 1) steps.push({ type: 'tap', code: 'KC_ENTER' })
  })
  return steps
}

function onChange(event: Event): void {
  const value = (event.target as HTMLTextAreaElement).value
  error.value = null
  const invalid = [...value].find((ch) => {
    const code = ch.charCodeAt(0)
    return !(code >= 0x20 && code <= 0x7e) && ch !== '\n'
  })
  if (invalid !== undefined) {
    const code = invalid.charCodeAt(0)
    error.value = `Character not supported: ${JSON.stringify(invalid)} (U+${code.toString(16).toUpperCase().padStart(2, '0')}). Only printable ASCII and newline are allowed.`
    return
  }
  if (value === '') {
    draft.clearKey(id.value)
    return
  }
  const slot = pickTextMacroSlot(snapshot.value!, draft.macros, draft.keyActions, currentAction.value)
  if (slot === null) {
    error.value = `All ${snapshot.value?.macroCount ?? 0} macro slots are in use. Clear a macro or pick the Macro panel.`
    return
  }
  draft.setMacro(slot, buildSteps(value))
  draft.setKey(props.layer, props.row, props.col, { kind: 'macro', index: slot })
}

const budgetLine = computed(() => {
  const b = budget.value
  if (!b) return ''
  return `${b.used} / ${b.total} bytes used`
})

const assignedSlot = computed(() => {
  const action = currentAction.value
  return action && action.kind === 'macro' ? action.index : null
})
</script>

<template>
  <div class="panel on">
    <textarea
      v-model="text"
      class="ksearch text-area"
      placeholder="Type text to send"
      aria-label="Type text to send"
      @change="onChange"
    ></textarea>
    <div v-if="error" class="pnote error-note" role="alert">{{ error }}</div>
    <div v-else-if="assignedSlot !== null" class="pnote">Assigned to Macro {{ assignedSlot }}</div>
    <div v-else class="pnote">Choosing a free macro slot automatically.</div>
    <div class="budget-line" :class="budget?.over ? 'over' : ''">
      {{ assignedSlot !== null ? `Macro ${assignedSlot} · ` : '' }}{{ budgetLine }}
    </div>
    <div v-if="!status.unlocked" class="pnote warn-note">Text macros need the pad unlocked to write.</div>
  </div>
</template>

<style scoped>
.text-area {
  resize: vertical;
  min-height: 64px;
  color: var(--text);
}

.error-note {
  color: var(--l9);
}

.warn-note {
  color: var(--l2);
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
