import { describe, expect, it } from 'vitest'
import { resolveKey } from './keymap'
import { fixtureSnapshot } from './fixture'

const snapshot = fixtureSnapshot()

describe('resolveKey', () => {
  it('returns the layer-0 shortcut directly', () => {
    const r = resolveKey(snapshot, 1, 0, 0, 0, 0)
    expect(r?.fromLayer).toBe(0)
    expect(r?.transparent).toBe(false)
    expect(r?.entry.action.kind).toBe('shortcut')
  })

  it('resolves transparent on layer 1 through the active layer 0', () => {
    const r = resolveKey(snapshot, 0b11, 0, 1, 1, 0)
    expect(r?.fromLayer).toBe(0)
    expect(r?.transparent).toBe(false)
    expect(r?.entry.qmk).toBe('M0')
  })

  it('falls through to the default layer for a previewed transparent layer', () => {
    const r = resolveKey(snapshot, 0b11, 0, 2, 0, 2)
    expect(r?.fromLayer).toBe(0)
    expect(r?.transparent).toBe(false)
    expect(r?.entry.qmk).toBe('LGUI(KC_ENTER)')
  })

  it('uses the default layer even when layerMask lacks its bit', () => {
    const r = resolveKey(snapshot, 0b10, 0, 2, 0, 2)
    expect(r?.fromLayer).toBe(0)
    expect(r?.transparent).toBe(false)
    expect(r?.entry.qmk).toBe('LGUI(KC_ENTER)')
  })

  it('stays transparent when every lower active layer is transparent', () => {
    const emptyLayers = fixtureSnapshot()
    emptyLayers.keymap[0] = emptyLayers.keymap[0].map((row) =>
      row.map(() => ({ raw: 0x0001, qmk: 'KC_TRNS', action: { kind: 'transparent' as const } })),
    )
    const r = resolveKey(emptyLayers, 0b11, 0, 1, 1, 1)
    expect(r?.transparent).toBe(true)
  })

  it('skips inactive intermediate layers but uses active ones', () => {
    const inactive = resolveKey(snapshot, 0b1, 0, 3, 0, 2)
    expect(inactive?.fromLayer).toBe(0)
    expect(inactive?.entry.qmk).toBe('LGUI(KC_ENTER)')
    const active = resolveKey(snapshot, 0b111, 0, 3, 0, 0)
    expect(active?.fromLayer).toBe(1)
    expect(active?.entry.qmk).toBe('LSHIFT(KC_LGUI)')
  })
})
