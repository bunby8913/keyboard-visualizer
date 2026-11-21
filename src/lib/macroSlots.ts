import type { Action, MacroStep, Snapshot } from './types'

export function effectiveMacros(
  snapshot: Snapshot,
  draftMacros: Map<number, MacroStep[]>,
): MacroStep[][] {
  return snapshot.macros.map((steps, i) => draftMacros.get(i) ?? steps)
}

export function referencedMacroIndices(
  snapshot: Snapshot,
  draftKeys: Map<string, Action>,
): Set<number> {
  const used = new Set<number>()
  for (const layer of snapshot.keymap) {
    for (const row of layer) {
      for (const entry of row) {
        if (entry.action.kind === 'macro') used.add(entry.action.index)
      }
    }
  }
  for (const action of draftKeys.values()) {
    if (action.kind === 'macro') used.add(action.index)
  }
  return used
}

export function referencedTapDanceIndices(
  snapshot: Snapshot,
  draftKeys: Map<string, Action>,
): Set<number> {
  const used = new Set<number>()
  for (const layer of snapshot.keymap) {
    for (const row of layer) {
      for (const entry of row) {
        if (entry.action.kind === 'tapDance') used.add(entry.action.index)
      }
    }
  }
  for (const action of draftKeys.values()) {
    if (action.kind === 'tapDance') used.add(action.index)
  }
  return used
}

export function pickTextMacroSlot(
  snapshot: Snapshot,
  draftMacros: Map<number, MacroStep[]>,
  draftKeys: Map<string, Action>,
  currentAction: Action | null,
): number | null {
  if (currentAction && currentAction.kind === 'macro') return currentAction.index
  const effective = effectiveMacros(snapshot, draftMacros)
  const used = referencedMacroIndices(snapshot, draftKeys)
  for (let i = 0; i < snapshot.macroCount; i++) {
    if (effective[i].length === 0 && !used.has(i)) return i
  }
  return null
}
