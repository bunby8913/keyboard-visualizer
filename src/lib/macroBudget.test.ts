import { beforeAll, describe, expect, it } from 'vitest'
import type { MacroStep } from './types'
import { macroBufferUsed, macroStepsBytes, stepBytes } from './macroBudget'
import { canonical, catalog, loadCatalog } from './keycodes'
import { fixtureSnapshot } from './fixture'

const rawOf = (code: string): number | undefined =>
  catalog.value.find((i) => i.qmk === canonical(code))?.raw

beforeAll(async () => {
  await loadCatalog()
})

describe('macroBudget', () => {
  it('counts 3 bytes per basic-code tap/down/up step', () => {
    const steps: MacroStep[] = fixtureSnapshot().macros[0]
    expect(steps).toHaveLength(6)
    expect(macroStepsBytes(steps, rawOf)).toBe(18)
  })

  it('counts the whole fixture buffer with separators', () => {
    const snap = fixtureSnapshot()
    expect(macroBufferUsed(snap.macros, rawOf)).toBe(52)
    expect(snap.macroBufferSize).toBe(347)
  })

  it('counts text steps as UTF-8 byte length', () => {
    expect(stepBytes({ type: 'text', text: 'hello' }, rawOf)).toBe(5)
    expect(stepBytes({ type: 'text', text: 'héllo' }, rawOf)).toBe(6)
    expect(stepBytes({ type: 'text', text: '' }, rawOf)).toBe(0)
  })

  it('counts delay steps as 4 bytes', () => {
    expect(stepBytes({ type: 'delay', ms: 250 }, rawOf)).toBe(4)
  })

  it('counts 4 bytes for non-basic codes (raw > 0xFF)', () => {
    expect(stepBytes({ type: 'tap', code: 'KC_LSHIFT' }, () => 0x100)).toBe(4)
    expect(stepBytes({ type: 'tap', code: 'KC_LSHIFT' }, rawOf)).toBe(3)
  })

  it('treats unknown codes as basic (3 bytes)', () => {
    expect(stepBytes({ type: 'tap', code: 'KC_UNKNOWN' }, rawOf)).toBe(3)
  })

  it('adds one separator byte per macro including empty ones', () => {
    expect(macroBufferUsed([[], [], []], rawOf)).toBe(3)
    expect(macroBufferUsed([[{ type: 'tap', code: 'KC_A' }]], rawOf)).toBe(4)
  })
})
