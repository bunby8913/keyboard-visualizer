import { beforeEach, describe, expect, it } from 'vitest'
import type { Action, MacroStep, TapDanceEdit } from '../lib/types'
import { useDraft } from './useDraft'

const KEY_F5: Action = { kind: 'key', code: 'KC_F5' }
const SHORTCUT: Action = { kind: 'shortcut', mods: { mods: ['ctrl', 'shift'], right: false }, code: 'KC_C' }
const MACRO_STEPS: MacroStep[] = [
  { type: 'down', code: 'KC_LSHIFT' },
  { type: 'tap', code: 'KC_V' },
  { type: 'up', code: 'KC_LSHIFT' },
]
const TD_EDIT: TapDanceEdit = {
  onTap: { kind: 'key', code: 'KC_X' },
  onHold: { kind: 'none' },
  onDoubleTap: { kind: 'none' },
  onTapHold: { kind: 'none' },
  tappingTerm: 200,
}

describe('useDraft', () => {
  beforeEach(() => {
    useDraft().discardAll()
  })

  it('tracks key, macro, tap-dance and meta drafts in count', () => {
    const draft = useDraft()
    expect(draft.count.value).toBe(0)
    draft.setKey(0, 1, 1, KEY_F5)
    draft.setMacro(2, MACRO_STEPS)
    draft.setTapDance(1, TD_EDIT)
    draft.setMeta(0, 0, 0, 'Snip', 'camera')
    expect(draft.count.value).toBe(4)
    expect(draft.isModified('0:1,1')).toBe(true)
    expect(draft.isModified('macro:2')).toBe(true)
    expect(draft.isModified('td:1')).toBe(true)
    expect(draft.isModified('0:0,0')).toBe(true)
    expect(draft.isModified('0:3,3')).toBe(false)
  })

  it('builds device changes from key, macro and tap-dance drafts', () => {
    const draft = useDraft()
    draft.setKey(0, 1, 1, KEY_F5)
    draft.setKey(1, 0, 0, SHORTCUT)
    draft.setMacro(2, MACRO_STEPS)
    draft.setTapDance(1, TD_EDIT)
    const changes = draft.toChanges()
    expect(changes).toContainEqual({ type: 'key', layer: 0, row: 1, col: 1, action: KEY_F5 })
    expect(changes).toContainEqual({ type: 'key', layer: 1, row: 0, col: 0, action: SHORTCUT })
    expect(changes).toContainEqual({ type: 'macro', index: 2, steps: MACRO_STEPS })
    expect(changes).toContainEqual({ type: 'tapDance', index: 1, value: TD_EDIT })
    expect(changes).toHaveLength(4)
  })

  it('excludes meta-only edits from device changes', () => {
    const draft = useDraft()
    draft.setMeta(0, 0, 0, 'Snip', null)
    expect(draft.toChanges()).toEqual([])
    expect(draft.count.value).toBe(1)
  })

  it('encodes draft actions through the backend', async () => {
    const draft = useDraft()
    draft.setKey(0, 1, 1, SHORTCUT)
    expect(draft.encoded('0:1,1')).toBeNull()
    await new Promise((resolve) => setTimeout(resolve, 500))
    const entry = draft.encoded('0:1,1')
    expect(entry?.action).toEqual(SHORTCUT)
    expect(entry?.qmk).toBe('LCTRL(LSHIFT(KC_C))')
  })

  it('clear() and discardAll() reset drafts', () => {
    const draft = useDraft()
    draft.setKey(0, 1, 1, KEY_F5)
    draft.setKey(1, 0, 0, SHORTCUT)
    draft.setMeta(0, 0, 0, 'Snip', null)
    draft.setMacro(2, MACRO_STEPS)
    draft.setTapDance(1, TD_EDIT)
    draft.clear('0:1,1')
    expect(draft.count.value).toBe(4)
    expect(draft.isModified('0:1,1')).toBe(false)
    draft.discardAll()
    expect(draft.count.value).toBe(0)
    expect(draft.toChanges()).toEqual([])
    expect(draft.isModified('macro:2')).toBe(false)
  })

  it('replaces an existing draft action for the same key', () => {
    const draft = useDraft()
    draft.setKey(0, 1, 1, KEY_F5)
    draft.setKey(0, 1, 1, { kind: 'transparent' })
    const changes = draft.toChanges()
    expect(changes).toHaveLength(1)
    expect(changes[0]).toEqual({ type: 'key', layer: 0, row: 1, col: 1, action: { kind: 'transparent' } })
  })

  it('produces a tapDance change from a draft tap-dance edit', () => {
    const draft = useDraft()
    draft.setTapDance(1, TD_EDIT)
    const changes = draft.toChanges()
    expect(changes).toEqual([
      {
        type: 'tapDance',
        index: 1,
        value: {
          onTap: { kind: 'key', code: 'KC_X' },
          onHold: { kind: 'none' },
          onDoubleTap: { kind: 'none' },
          onTapHold: { kind: 'none' },
          tappingTerm: 200,
        },
      },
    ])
  })

  it('clearKey removes only the key draft, keeping meta', () => {
    const draft = useDraft()
    draft.setKey(0, 0, 0, KEY_F5)
    draft.setMeta(0, 0, 0, 'Snip', null)
    draft.clearKey('0:0,0')
    expect(draft.keyActions.has('0:0,0')).toBe(false)
    expect(draft.meta.has('0:0,0')).toBe(true)
    expect(draft.count.value).toBe(1)
  })
})
