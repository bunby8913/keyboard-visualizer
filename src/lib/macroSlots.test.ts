import { describe, expect, it } from 'vitest'
import type { Action, MacroStep, Snapshot } from './types'
import { fixtureSnapshot } from './fixture'
import { pickTextMacroSlot, referencedMacroIndices } from './macroSlots'

const TEXT: MacroStep = { type: 'text', text: 'hi' }

function withMacros(macros: MacroStep[][], patch?: Partial<Snapshot>): Snapshot {
  const snap = fixtureSnapshot()
  snap.macros = macros
  return { ...snap, ...patch }
}

function keymapWithMacro(index: number): Snapshot['keymap'] {
  const snap = fixtureSnapshot()
  snap.keymap[0][3][3] = { raw: 0x7702, qmk: `M${index}`, action: { kind: 'macro', index } }
  return snap.keymap
}

describe('pickTextMacroSlot', () => {
  it('reuses the slot of the current macro action', () => {
    const snap = fixtureSnapshot()
    const current: Action = { kind: 'macro', index: 5 }
    expect(pickTextMacroSlot(snap, new Map(), new Map(), current)).toBe(5)
  })

  it('picks the first empty unreferenced slot', () => {
    const snap = fixtureSnapshot()
    expect(pickTextMacroSlot(snap, new Map(), new Map(), null)).toBe(2)
  })

  it('skips slots referenced by keymap actions', () => {
    const snap = withMacros(fixtureSnapshot().macros, { keymap: keymapWithMacro(2) })
    expect(pickTextMacroSlot(snap, new Map(), new Map(), null)).toBe(3)
  })

  it('skips slots made non-empty by draft overlay', () => {
    const snap = fixtureSnapshot()
    const draftMacros = new Map<number, MacroStep[]>([[2, [TEXT]]])
    expect(pickTextMacroSlot(snap, draftMacros, new Map(), null)).toBe(3)
  })

  it('skips slots referenced by draft key actions', () => {
    const snap = fixtureSnapshot()
    const draftKeys = new Map<string, Action>([['0:1,1', { kind: 'macro', index: 2 }]])
    expect(pickTextMacroSlot(snap, new Map(), draftKeys, null)).toBe(3)
  })

  it('returns null when every slot is taken', () => {
    const snap = withMacros(
      Array.from({ length: 16 }, (_, i) => [{ type: 'text' as const, text: `m${i}` }]),
      { keymap: fixtureSnapshot().keymap },
    )
    const draftKeys = new Map<string, Action>()
    for (let i = 0; i < 16; i++) draftKeys.set(`0:1,${i % 4}`, { kind: 'macro', index: i })
    expect(pickTextMacroSlot(snap, new Map(), draftKeys, null)).toBeNull()
  })
})

describe('referencedMacroIndices', () => {
  it('collects indices from keymap and draft', () => {
    const snap = withMacros(fixtureSnapshot().macros, { keymap: keymapWithMacro(4) })
    const draftKeys = new Map<string, Action>([['1:0,0', { kind: 'macro', index: 6 }]])
    const used = referencedMacroIndices(snap, draftKeys)
    expect(used.has(4)).toBe(true)
    expect(used.has(6)).toBe(true)
    expect(used.has(2)).toBe(false)
  })
})
