<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import type { Action, KeyEntry, MacroStep } from '../lib/types'
import { applyChanges, onEvent } from '../lib/api'
import { useDevice } from '../composables/useDevice'
import { useProfile } from '../composables/useProfile'
import { useDraft } from '../composables/useDraft'
import { useMacroBudget } from '../composables/useMacroBudget'
import { describeAction, detectOs, summarizeMacro } from '../lib/labels'
import UnlockDialog from './UnlockDialog.vue'

const emit = defineEmits<{ close: [] }>()

const { status, snapshot } = useDevice()
const { profile } = useProfile()
const draft = useDraft()
const budget = useMacroBudget()
const os = detectOs()

const backup = ref(true)
const phase = ref<'review' | 'progress' | 'result'>('review')
const progress = ref<{ done: number; total: number; label: string }>({ done: 0, total: 0, label: '' })
const resultErrors = ref<string[]>([])
const backupPath = ref<string | null>(null)
const verified = ref(false)
const showUnlock = ref(false)

interface ReviewRow { path: string; before: string; after: string; isNew: boolean }

const deviceChanges = computed(() => draft.toChanges())

const metaOnly = computed(() => deviceChanges.value.length === 0 && draft.meta.size > 0)

const hasMacroChange = computed(() => deviceChanges.value.some((c) => c.type === 'macro'))

function describeEntry(entry: KeyEntry | null, layer: number, row: number, col: number): string {
  if (!entry) return '—'
  const d = describeAction(entry, { os, snapshot: snapshot.value, profile: profile.value, layer, row, col })
  return d.label === '—' && d.kind === 'empty' ? '—' : d.label
}

function summarize(steps: MacroStep[] | undefined): string {
  if (!steps || steps.length === 0) return '—'
  return summarizeMacro(steps, os) || '—'
}

const rows = computed<ReviewRow[]>(() => {
  const out: ReviewRow[] = []
  for (const change of deviceChanges.value) {
    if (change.type === 'key') {
      const original = snapshot.value?.keymap[change.layer]?.[change.row]?.[change.col] ?? null
      const draftEntry = draft.encoded(`${change.layer}:${change.row},${change.col}`)
      const fallback: KeyEntry = { raw: 0, qmk: '', action: change.action }
      const before = original ? describeEntry(original, change.layer, change.row, change.col) : '—'
      const after = describeEntry(draftEntry ?? fallback, change.layer, change.row, change.col)
      out.push({ path: `L${change.layer} ${change.row},${change.col}`, before, after, isNew: before === '—' })
    } else if (change.type === 'macro') {
      const before = summarize(snapshot.value?.macros[change.index])
      const after = summarize(change.steps)
      out.push({ path: `Macro ${change.index}`, before, after, isNew: before === '—' })
    } else {
      const td = snapshot.value?.tapDances[change.index]
      const beforeEntry: KeyEntry | null = td?.onTap ?? null
      const before = beforeEntry ? describeEntry(beforeEntry, -1, 0, 0) : '—'
      const afterEntry: KeyEntry = { raw: 0, qmk: '', action: change.value.onTap as Action }
      const after = describeEntry(afterEntry, -1, 0, 0)
      out.push({ path: `Tap-dance ${change.index}`, before, after, isNew: before === '—' })
    }
  }
  for (const [id, m] of draft.meta) {
    const [l, rc] = id.split(':')
    const [r, c] = rc.split(',').map(Number)
    const parts: string[] = []
    if (m.label) parts.push(`label “${m.label}”`)
    if (m.icon) parts.push(`icon ${m.icon}`)
    if (parts.length === 0) continue
    out.push({ path: `L${l} ${r},${c}`, before: '', after: parts.join(' · '), isNew: true })
  }
  return out
})

let unlisten: (() => void) | null = null

onMounted(async () => {
  window.addEventListener('keydown', onKeydown)
  unlisten = await onEvent('apply://progress', (p) => {
    progress.value = p
  })
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  unlisten?.()
  unlisten = null
})

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape' && phase.value === 'review') emit('close')
}

async function saveMetaProfile(): Promise<void> {
  const current = profile.value
  if (!current) return
  const keys = { ...current.keys }
  for (const [id, m] of draft.meta) {
    const l = Number(id.split(':')[0])
    const [r, c] = id.split(':')[1].split(',').map(Number)
    const raw = snapshot.value?.keymap[l]?.[r]?.[c]?.raw ?? 0
    keys[id] = { label: m.label, icon: m.icon, raw }
  }
  await useProfile().save({ keys })
}

async function write(): Promise<void> {
  if (metaOnly.value) {
    await saveMetaProfile()
    draft.discardAll()
    emit('close')
    return
  }
  phase.value = 'progress'
  try {
    const report = await applyChanges(deviceChanges.value, backup.value, draft.draftUid.value)
    verified.value = report.verified
    resultErrors.value = report.errors
    backupPath.value = report.backupPath
    if (report.verified && report.errors.length === 0) {
      await saveMetaProfile()
      draft.discardAll()
      emit('close')
      return
    }
    phase.value = 'result'
  } catch (err) {
    verified.value = false
    resultErrors.value = [err instanceof Error ? err.message : String(err)]
    backupPath.value = null
    phase.value = 'result'
  }
}

const progressPct = computed(() => {
  if (progress.value.total === 0) return 0
  return Math.round((progress.value.done / progress.value.total) * 100)
})

const budgetBlocked = computed(() => deviceChanges.value.length > 0 && budget.value?.over === true)
</script>

<template>
  <div class="dialog-backdrop" @click.self="phase === 'review' && emit('close')">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="review-title">
      <template v-if="phase === 'review'">
        <h5 id="review-title">Review &amp; apply</h5>
        <div class="dsub">
          {{ deviceChanges.length }} device change{{ deviceChanges.length === 1 ? '' : 's' }} will be written to
          {{ status.deviceName ?? 'the pad' }}<template v-if="draft.meta.size > 0">, plus {{ draft.meta.size }} label/icon update{{ draft.meta.size === 1 ? '' : 's' }}</template>.
        </div>
        <div class="diffs">
          <div v-for="row in rows" :key="`${row.path}-${row.after}`" class="diff">
            <span class="path">{{ row.path }}</span>
            <span v-if="row.isNew && row.before === '—'" class="new">NEW</span>
            <span v-else class="from">{{ row.before || '·' }}</span>
            <span class="arrow">→</span>
            <span class="to">{{ row.after }}</span>
          </div>
          <div v-if="rows.length === 0" class="dsub">No changes.</div>
        </div>
        <label v-if="!metaOnly" class="drow">
          <input v-model="backup" type="checkbox">
          Back up current device config first (<span class="mono">.vil</span>)
        </label>
        <div v-if="hasMacroChange && !status.unlocked" class="warnrow">
          ⚠ Macros need the pad unlocked.
          <button type="button" class="btn" @click="showUnlock = true">Unlock</button>
        </div>
        <div v-if="budgetBlocked" class="warnrow dangerrow" role="alert">
          ⚠ Macro buffer over budget: {{ budget?.used }} / {{ budget?.total }} bytes. Trim macro steps before writing.
        </div>
        <div class="dactions">
          <button type="button" class="btn" @click="emit('close')">Cancel</button>
          <button
            type="button"
            class="btn primary"
            :disabled="budgetBlocked"
            @click="write"
          >
            {{ metaOnly ? 'Save labels' : 'Write to pad' }}
          </button>
        </div>
      </template>

      <template v-else-if="phase === 'progress'">
        <h5 id="review-title">Writing to pad…</h5>
        <div class="prog" role="progressbar" :aria-valuenow="progressPct" aria-valuemin="0" aria-valuemax="100">
          <i :style="{ width: `${progressPct}%` }"></i>
        </div>
        <div class="prog-line">{{ progress.done }}/{{ progress.total }} · {{ progress.label }}</div>
      </template>

      <template v-else>
        <h5 id="review-title">{{ verified ? 'Finished' : 'Apply failed' }}</h5>
        <div v-if="verified" class="prog-line ok-line">Verified ✓</div>
        <ul v-else class="errlist">
          <li v-for="(e, i) in resultErrors" :key="i">{{ e }}</li>
        </ul>
        <div v-if="backupPath" class="dsub">Backup: <span class="mono">{{ backupPath }}</span></div>
        <div class="dactions">
          <button type="button" class="btn" @click="emit('close')">Close</button>
        </div>
      </template>
    </div>
  </div>
  <UnlockDialog v-if="showUnlock" @close="showUnlock = false" />
</template>

<style scoped>
.diffs {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-bottom: 12px;
  max-height: 260px;
  overflow-y: auto;
}

.diff {
  display: flex;
  gap: 10px;
  align-items: baseline;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: var(--r1);
  padding: 7px 11px;
  font-family: var(--mono);
  font-size: 11.5px;
  color: var(--muted);
}

.diff .path {
  color: var(--accent);
  min-width: 70px;
}

.diff .from {
  color: var(--faint);
}

.diff .arrow {
  color: var(--faint);
}

.diff .to {
  color: var(--text);
}

.diff .new {
  color: var(--l5);
  font-size: 9px;
  letter-spacing: 0.08em;
}

.drow {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--muted);
  margin-bottom: 12px;
}

.warnrow {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 12px;
  color: var(--l2);
  background: color-mix(in srgb, var(--l2) 8%, var(--surface-2));
  border: 1px solid color-mix(in srgb, var(--l2) 40%, var(--border));
  border-radius: var(--r1);
  padding: 8px 12px;
  margin-bottom: 12px;
}

.dangerrow {
  color: var(--l9);
  background: color-mix(in srgb, var(--l9) 8%, var(--surface-2));
  border-color: color-mix(in srgb, var(--l9) 40%, var(--border));
}

.dactions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
}

.ok-line {
  color: var(--l5);
  margin-bottom: 10px;
}

.errlist {
  margin: 0 0 10px 18px;
  font-size: 12px;
  color: var(--l9);
}
</style>
