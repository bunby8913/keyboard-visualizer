import { computed, reactive, ref } from 'vue'
import type { Action, Change, KeyEntry, MacroStep, TapDanceEdit } from '../lib/types'
import { encodeAction, onEvent } from '../lib/api'
import { resolveKey } from '../lib/keymap'
import { useDevice } from './useDevice'
import { useToast } from './useToast'

export interface DraftMeta { label: string | null; icon: string | null }

export interface EffectiveKey {
  entry: KeyEntry | null
  fromLayer: number
  transparent: boolean
  pending: boolean
  modified: boolean
}

const keyActions = reactive(new Map<string, Action>())
const macros = reactive(new Map<number, MacroStep[]>())
const tapDances = reactive(new Map<number, TapDanceEdit>())
const meta = reactive(new Map<string, DraftMeta>())
const encodedEntries = reactive(new Map<string, KeyEntry>())
const encodeErrors = reactive(new Map<string, string>())

const draftUid = ref<string | null>(null)

const actionEncodeCache = new Map<string, KeyEntry>()
const pendingEncode = new Set<string>()
let encodeTimer: ReturnType<typeof setTimeout> | null = null

const count = computed(() => keyActions.size + macros.size + tapDances.size + meta.size)

function captureUid(): void {
  if (draftUid.value !== null) return
  draftUid.value = useDevice().snapshot.value?.uid ?? null
}

function discardForDeviceSwitch(): void {
  if (count.value === 0) return
  discardAllNow()
  useToast().toast('Pending changes discarded — a different keyboard was connected')
}

function discardAllNow(): void {
  keyActions.clear()
  macros.clear()
  tapDances.clear()
  meta.clear()
  encodedEntries.clear()
  encodeErrors.clear()
  pendingEncode.clear()
  draftUid.value = null
}

let watchersBound = false

function bindWatchers(): void {
  if (watchersBound) return
  watchersBound = true
  void onEvent('device://snapshot', (snap) => {
    if (draftUid.value !== null && snap.uid !== draftUid.value) discardForDeviceSwitch()
  })
  void onEvent('device://status', (st) => {
    if (st.state !== 'connected') discardForDeviceSwitch()
  })
}

function scheduleEncode(): void {
  if (encodeTimer) return
  encodeTimer = setTimeout(() => {
    encodeTimer = null
    const jobs = [...pendingEncode]
    pendingEncode.clear()
    for (const id of jobs) void encodeJob(id)
  }, 300)
}

async function encodeJob(id: string): Promise<void> {
  const action = keyActions.get(id)
  if (!action) return
  const cacheKey = JSON.stringify(action)
  const cached = actionEncodeCache.get(cacheKey)
  if (cached) {
    encodedEntries.set(id, cached)
    encodeErrors.delete(id)
    return
  }
  try {
    const entry = await encodeAction(action)
    actionEncodeCache.set(cacheKey, entry)
    encodedEntries.set(id, entry)
    encodeErrors.delete(id)
  } catch (err) {
    encodeErrors.set(id, err instanceof Error ? err.message : String(err))
  }
}

function sameAction(a: Action | undefined, b: Action): boolean {
  return a !== undefined && JSON.stringify(a) === JSON.stringify(b)
}

export function useDraft() {
  function setKey(layer: number, row: number, col: number, action: Action): void {
    captureUid()
    bindWatchers()
    const id = `${layer}:${row},${col}`
    if (sameAction(keyActions.get(id), action)) return
    keyActions.set(id, action)
    pendingEncode.add(id)
    scheduleEncode()
  }

  function setMeta(layer: number, row: number, col: number, label: string | null, icon: string | null): void {
    captureUid()
    bindWatchers()
    meta.set(`${layer}:${row},${col}`, { label, icon })
  }

  function setMacro(index: number, steps: MacroStep[]): void {
    captureUid()
    bindWatchers()
    macros.set(index, steps)
  }

  function setTapDance(index: number, edit: TapDanceEdit): void {
    captureUid()
    bindWatchers()
    tapDances.set(index, edit)
  }

  function isModified(id: string): boolean {
    if (id.startsWith('macro:')) return macros.has(Number(id.slice(6)))
    if (id.startsWith('td:')) return tapDances.has(Number(id.slice(3)))
    return keyActions.has(id) || meta.has(id)
  }

  function clear(id: string): void {
    if (id.startsWith('macro:')) macros.delete(Number(id.slice(6)))
    else if (id.startsWith('td:')) tapDances.delete(Number(id.slice(3)))
    else {
      keyActions.delete(id)
      meta.delete(id)
    }
    encodedEntries.delete(id)
    encodeErrors.delete(id)
  }

  function clearKey(id: string): void {
    keyActions.delete(id)
    encodedEntries.delete(id)
    encodeErrors.delete(id)
  }

  function discardAll(): void {
    discardAllNow()
  }

  function encoded(id: string): KeyEntry | null {
    return encodedEntries.get(id) ?? null
  }

  function encodeError(id: string): string | null {
    return encodeErrors.get(id) ?? null
  }

  function effectiveEntry(layer: number, row: number, col: number): EffectiveKey | null {
    const id = `${layer}:${row},${col}`
    if (keyActions.has(id)) {
      const entry = encodedEntries.get(id) ?? null
      return { entry, fromLayer: layer, transparent: false, pending: entry === null, modified: true }
    }
    const device = useDevice()
    const snap = device.snapshot.value
    if (!snap) return null
    const ls = device.layerState.value
    const resolved = resolveKey(snap, ls.layerMask, ls.defaultLayer, layer, row, col)
    if (!resolved) return null
    return {
      entry: resolved.entry,
      fromLayer: resolved.fromLayer,
      transparent: resolved.transparent,
      pending: false,
      modified: meta.has(id),
    }
  }

  function toChanges(): Change[] {
    const changes: Change[] = []
    for (const [id, action] of keyActions) {
      const [l, rc] = id.split(':')
      const [r, c] = rc.split(',').map(Number)
      changes.push({ type: 'key', layer: Number(l), row: r, col: c, action })
    }
    for (const [index, steps] of macros) {
      changes.push({ type: 'macro', index, steps })
    }
    for (const [index, value] of tapDances) {
      changes.push({ type: 'tapDance', index, value })
    }
    return changes
  }

  return {
    keyActions,
    macros,
    tapDances,
    meta,
    encodedEntries,
    encodeErrors,
    count,
    draftUid,
    isModified,
    setKey,
    setMeta,
    setMacro,
    setTapDance,
    clear,
    clearKey,
    discardAll,
    encoded,
    encodeError,
    effectiveEntry,
    toChanges,
  }
}
