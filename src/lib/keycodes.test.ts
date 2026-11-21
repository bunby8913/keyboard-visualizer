import { beforeAll, describe, expect, it } from 'vitest'
import { canonical, domCodeToKeycode, loadCatalog } from './keycodes'

describe('canonical()', () => {
  it('maps static aliases to canonical names', () => {
    expect(canonical('KC_ENT')).toBe('KC_ENTER')
    expect(canonical('KC_ESC')).toBe('KC_ESCAPE')
    expect(canonical('KC_BSPC')).toBe('KC_BSPACE')
    expect(canonical('KC_SPC')).toBe('KC_SPACE')
    expect(canonical('KC_DEL')).toBe('KC_DELETE')
    expect(canonical('KC_INS')).toBe('KC_INSERT')
    expect(canonical('KC_PGDN')).toBe('KC_PGDOWN')
    expect(canonical('KC_RGHT')).toBe('KC_RIGHT')
    expect(canonical('KC_CAPS')).toBe('KC_CAPSLOCK')
    expect(canonical('KC_PSCR')).toBe('KC_PSCREEN')
    expect(canonical('KC_LCTL')).toBe('KC_LCTRL')
    expect(canonical('KC_LSFT')).toBe('KC_LSHIFT')
    expect(canonical('KC_LOPT')).toBe('KC_LALT')
    expect(canonical('KC_LCMD')).toBe('KC_LGUI')
    expect(canonical('KC_LWIN')).toBe('KC_LGUI')
    expect(canonical('KC_RCTL')).toBe('KC_RCTRL')
    expect(canonical('KC_RSFT')).toBe('KC_RSHIFT')
    expect(canonical('KC_ALGR')).toBe('KC_RALT')
    expect(canonical('KC_RCMD')).toBe('KC_RGUI')
    expect(canonical('KC_AUDIO_MUTE')).toBe('KC_MUTE')
    expect(canonical('KC_LBRC')).toBe('KC_LBRACKET')
    expect(canonical('KC_RBRC')).toBe('KC_RBRACKET')
    expect(canonical('KC_BSLS')).toBe('KC_BSLASH')
    expect(canonical('KC_SCLN')).toBe('KC_SCOLON')
    expect(canonical('KC_QUOT')).toBe('KC_QUOTE')
    expect(canonical('KC_GRV')).toBe('KC_GRAVE')
    expect(canonical('KC_COMM')).toBe('KC_COMMA')
    expect(canonical('KC_SLSH')).toBe('KC_SLASH')
    expect(canonical('KC_MINS')).toBe('KC_MINUS')
    expect(canonical('KC_EQL')).toBe('KC_EQUAL')
  })

  it('leaves canonical names and unknown names untouched', () => {
    expect(canonical('KC_ENTER')).toBe('KC_ENTER')
    expect(canonical('KC_A')).toBe('KC_A')
    expect(canonical('KC_WHATEVER')).toBe('KC_WHATEVER')
  })

  it('merges aliases from the loaded catalog', async () => {
    await loadCatalog()
    expect(canonical('KC_P1')).toBe('KC_KP_1')
    expect(canonical('KC_P0')).toBe('KC_KP_0')
    const kp1 = (await loadCatalog()).find((i) => i.qmk === 'KC_KP_1')
    expect(kp1?.aliases).toContain('KC_P1')
  })
})

describe('domCodeToKeycode()', () => {
  it('maps letters and digits', () => {
    expect(domCodeToKeycode('KeyA')).toBe('KC_A')
    expect(domCodeToKeycode('KeyZ')).toBe('KC_Z')
    expect(domCodeToKeycode('Digit1')).toBe('KC_1')
    expect(domCodeToKeycode('Digit0')).toBe('KC_0')
  })

  it('maps editing and navigation keys', () => {
    expect(domCodeToKeycode('Enter')).toBe('KC_ENTER')
    expect(domCodeToKeycode('Backspace')).toBe('KC_BSPACE')
    expect(domCodeToKeycode('Escape')).toBe('KC_ESCAPE')
    expect(domCodeToKeycode('Space')).toBe('KC_SPACE')
    expect(domCodeToKeycode('Tab')).toBe('KC_TAB')
    expect(domCodeToKeycode('ArrowLeft')).toBe('KC_LEFT')
    expect(domCodeToKeycode('ArrowRight')).toBe('KC_RIGHT')
    expect(domCodeToKeycode('ArrowUp')).toBe('KC_UP')
    expect(domCodeToKeycode('ArrowDown')).toBe('KC_DOWN')
    expect(domCodeToKeycode('Delete')).toBe('KC_DELETE')
    expect(domCodeToKeycode('Home')).toBe('KC_HOME')
    expect(domCodeToKeycode('End')).toBe('KC_END')
    expect(domCodeToKeycode('PageUp')).toBe('KC_PGUP')
    expect(domCodeToKeycode('PageDown')).toBe('KC_PGDOWN')
    expect(domCodeToKeycode('Insert')).toBe('KC_INSERT')
  })

  it('maps punctuation and function keys', () => {
    expect(domCodeToKeycode('Minus')).toBe('KC_MINUS')
    expect(domCodeToKeycode('Equal')).toBe('KC_EQUAL')
    expect(domCodeToKeycode('BracketLeft')).toBe('KC_LBRACKET')
    expect(domCodeToKeycode('BracketRight')).toBe('KC_RBRACKET')
    expect(domCodeToKeycode('Backslash')).toBe('KC_BSLASH')
    expect(domCodeToKeycode('Semicolon')).toBe('KC_SCOLON')
    expect(domCodeToKeycode('Quote')).toBe('KC_QUOTE')
    expect(domCodeToKeycode('Backquote')).toBe('KC_GRAVE')
    expect(domCodeToKeycode('Comma')).toBe('KC_COMMA')
    expect(domCodeToKeycode('Period')).toBe('KC_DOT')
    expect(domCodeToKeycode('Slash')).toBe('KC_SLASH')
    expect(domCodeToKeycode('F1')).toBe('KC_F1')
    expect(domCodeToKeycode('F24')).toBe('KC_F24')
  })

  it('maps numpad and modifier keys', () => {
    expect(domCodeToKeycode('Numpad5')).toBe('KC_KP_5')
    expect(domCodeToKeycode('NumpadAdd')).toBe('KC_KP_PLUS')
    expect(domCodeToKeycode('NumpadDecimal')).toBe('KC_KP_DOT')
    expect(domCodeToKeycode('ControlLeft')).toBe('KC_LCTRL')
    expect(domCodeToKeycode('ShiftRight')).toBe('KC_RSHIFT')
    expect(domCodeToKeycode('MetaLeft')).toBe('KC_LGUI')
    expect(domCodeToKeycode('AltRight')).toBe('KC_RALT')
  })

  it('returns null for unknown codes', () => {
    expect(domCodeToKeycode('FakeCode')).toBeNull()
  })
})

beforeAll(() => {
  void loadCatalog()
})
