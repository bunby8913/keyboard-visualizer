import { describe, expect, it } from 'vitest'
import { ICON_NAMES, isAmbiguousAutoIcon, resolveCompactIcon, resolveIcon } from './icons'

describe('icon registry', () => {
  it('resolves known names and rejects unknown names', () => {
    expect(resolveIcon('copy')).not.toBeNull()
    expect(resolveIcon('redo-2')).not.toBeNull()
    expect(resolveIcon('sun-dim')).not.toBeNull()
    expect(resolveIcon('delete')).not.toBeNull()
    expect(resolveIcon('not-a-real-icon')).toBeNull()
    expect(resolveIcon(null)).toBeNull()
  })

  it('includes the names that labels.ts maps to', () => {
    for (const name of ['copy', 'clipboard-paste', 'scissors', 'undo-2', 'redo-2', 'plus', 'x']) {
      expect(ICON_NAMES).toContain(name)
    }
  })
})

describe('resolveCompactIcon', () => {
  it('shows a recognizable auto icon in place of the label', () => {
    expect(resolveCompactIcon('copy')).not.toBeNull()
    expect(resolveCompactIcon('play')).not.toBeNull()
    expect(resolveCompactIcon('volume-x')).not.toBeNull()
    expect(resolveCompactIcon('arrow-left')).not.toBeNull()
  })

  it('falls back to the label for an ambiguous auto icon', () => {
    expect(isAmbiguousAutoIcon('mouse-pointer-2')).toBe(true)
    expect(resolveCompactIcon('mouse-pointer-2')).toBeNull()
    // The shared layers stack hides both the op and the target layer.
    expect(isAmbiguousAutoIcon('layers')).toBe(true)
    expect(resolveCompactIcon('layers')).toBeNull()
  })

  it('lets a custom icon win, even an ambiguous one', () => {
    expect(resolveCompactIcon('mouse-pointer-2', true)).not.toBeNull()
    expect(resolveCompactIcon('layers', true)).not.toBeNull()
    expect(resolveCompactIcon('camera', true)).not.toBeNull()
  })

  it('falls back to the label for an unknown icon, custom or not', () => {
    expect(resolveCompactIcon('not-a-real-icon')).toBeNull()
    expect(resolveCompactIcon('not-a-real-icon', true)).toBeNull()
    expect(resolveCompactIcon(null)).toBeNull()
    expect(resolveCompactIcon(null, true)).toBeNull()
  })
})
