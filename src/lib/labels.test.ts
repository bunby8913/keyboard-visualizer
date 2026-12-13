import { describe, expect, it } from 'vitest'
import { describeAction } from './labels'
import { resolveCompactIcon, resolveIcon } from './icons'
import { fixtureProfile, fixtureSnapshot, minipegSnapshot } from './fixture'
import type { KeyEntry, Mod } from './types'
import type { DescribeCtx } from './labels'

const snapshot = fixtureSnapshot()
const profile = fixtureProfile()

function ctx(os: 'mac' | 'linux', layer: number, row: number, col: number): DescribeCtx {
  return { os, snapshot, profile, layer, row, col }
}

function entryAt(layer: number, row: number, col: number): KeyEntry {
  return snapshot.keymap[layer][row][col]
}

describe('describeAction on the kowgary16 fixture', () => {
  it('describes the right-gui copy shortcut on mac', () => {
    const d = describeAction(entryAt(0, 0, 0), ctx('mac', 0, 0, 0))
    expect(d.kind).toBe('shortcut')
    expect(d.label).toBe('Copy')
    expect(d.sub).toBe('⌘C')
    expect(d.icon).toBe('copy')
  })

  it('uses Super text and an R prefix on linux for the right-gui shortcut', () => {
    const d = describeAction(entryAt(0, 0, 0), ctx('linux', 0, 0, 0))
    expect(d.kind).toBe('shortcut')
    expect(d.label).toBe('Super+C')
    expect(d.sub).toBe('RSuper+C')
  })

  it('describes paste and send on mac', () => {
    const paste = describeAction(entryAt(0, 0, 1), ctx('mac', 0, 0, 1))
    expect(paste.label).toBe('Paste')
    expect(paste.sub).toBe('⌘V')
    expect(paste.icon).toBe('clipboard-paste')
    const send = describeAction(entryAt(0, 0, 2), ctx('mac', 0, 0, 2))
    expect(send.label).toBe('Send')
    expect(send.sub).toBe('⌘↩')
    expect(send.icon).toBe('corner-down-left')
  })

  it('falls back to Super text on linux for non-ctrl shortcuts', () => {
    const send = describeAction(entryAt(0, 0, 2), ctx('linux', 0, 0, 2))
    expect(send.label).toBe('Super+Enter')
    expect(send.sub).toBe('Super+Enter')
  })

  it('summarizes macro 0 as a chord glyph combo', () => {
    const d = describeAction(entryAt(0, 1, 0), ctx('mac', 0, 1, 0))
    expect(d.kind).toBe('macro')
    expect(d.label).toBe('Macro 0')
    expect(d.compactLabel).toBe('M0')
    expect(d.sub).toBe('⌘⌥3')
    const linux = describeAction(entryAt(0, 1, 0), ctx('linux', 0, 1, 0))
    expect(linux.sub).toBe('Super+Alt+3')
  })

  it('describes the shift+gui shortcut as a glyph combo on both OSes', () => {
    const mac = describeAction(entryAt(1, 0, 0), ctx('mac', 1, 0, 0))
    expect(mac.kind).toBe('shortcut')
    expect(mac.label).toBe('⇧⌘')
    const linux = describeAction(entryAt(1, 0, 0), ctx('linux', 1, 0, 0))
    expect(linux.label).toBe('Shift+Super')
    expect(linux.sub).toBe('Shift+Super')
  })

  it('describes the plain gui key as a modifier', () => {
    const mac = describeAction(entryAt(1, 0, 1), ctx('mac', 1, 0, 1))
    expect(mac.kind).toBe('modifier')
    expect(mac.label).toBe('⌘')
    expect(mac.sub).toBe('Command')
    expect(mac.icon).toBe('command')
    const linux = describeAction(entryAt(1, 0, 1), ctx('linux', 1, 0, 1))
    expect(linux.label).toBe('Super')
    expect(linux.sub).toBe('')
  })

  it('describes TO(0) as a layer action with the profile layer name', () => {
    const d = describeAction(entryAt(1, 3, 3), ctx('mac', 1, 3, 3))
    expect(d.kind).toBe('layer')
    expect(d.label).toBe('Go to Base')
    expect(d.sub).toBe('TO(0)')
    expect(d.icon).toBe('layers')
    expect(d.compactLabel).toBe('TO0')
    // The shared auto layers icon stays out of compact keys.
    expect(resolveCompactIcon(d.icon, d.iconCustom ?? false)).toBeNull()
  })

  it('describes empty and transparent entries', () => {
    const empty = describeAction(entryAt(0, 0, 3), ctx('mac', 0, 0, 3))
    expect(empty.kind).toBe('empty')
    expect(empty.label).toBe('—')
    const transparent = describeAction(entryAt(1, 1, 1), ctx('mac', 1, 1, 1))
    expect(transparent.kind).toBe('transparent')
    expect(transparent.label).toBe('—')
    expect(transparent.sub).toBe('▽')
  })

  it('describes a tap-dance entry from its tap action', () => {
    const entry: KeyEntry = { raw: 0x7701, qmk: 'TD(0)', action: { kind: 'tapDance', index: 0 } }
    const d = describeAction(entry, ctx('mac', 0, 2, 0))
    expect(d.kind).toBe('tapDance')
    expect(d.label).toBe('Copy')
    expect(d.sub).toBe('tap-dance 0')
    expect(d.icon).toBe('copy')
  })

  it('applies a profile label override', () => {
    const withOverride = { ...profile, keys: { '0:0,0': { label: 'Snip', icon: 'camera', raw: 0x1806 } } }
    const d = describeAction(entryAt(0, 0, 0), { os: 'mac', snapshot, profile: withOverride, layer: 0, row: 0, col: 0 })
    expect(d.label).toBe('Snip')
    expect(d.icon).toBe('camera')
  })

  it('uses a macro name override from the profile', () => {
    const withName = { ...profile, macroNames: { '0': 'Screenshot desktop' } }
    const d = describeAction(entryAt(0, 1, 0), { os: 'mac', snapshot, profile: withName, layer: 0, row: 1, col: 0 })
    expect(d.label).toBe('Screenshot desktop')
    expect(d.compactLabel).toBeUndefined()
  })
})

describe('compact labels for full keyboards', () => {
  function keyEntry(code: string): KeyEntry {
    return { raw: 0, qmk: code, action: { kind: 'key', code } }
  }

  function shortcutEntry(mods: Mod[], code: string): KeyEntry {
    return { raw: 0, qmk: '', action: { kind: 'shortcut', mods: { mods, right: false }, code } }
  }

  function describe(code: string, os: 'mac' | 'linux') {
    return describeAction(keyEntry(code), { os, snapshot: null, profile: null, layer: 0, row: 0, col: 0 })
  }

  it('shows punctuation as the character on both OSes', () => {
    for (const [code, glyph] of [
      ['KC_SCOLON', ';'], ['KC_QUOTE', "'"], ['KC_COMMA', ','], ['KC_DOT', '.'],
      ['KC_SLASH', '/'], ['KC_GRAVE', '`'], ['KC_MINUS', '-'], ['KC_EQUAL', '='],
      ['KC_BSLASH', '\\'], ['KC_LBRACKET', '['], ['KC_RBRACKET', ']'],
    ] as [string, string][]) {
      expect(describe(code, 'mac').label).toBe(glyph)
      expect(describe(code, 'linux').label).toBe(glyph)
    }
  })

  it('renders compact modifier and editing names', () => {
    expect(describe('KC_ESCAPE', 'linux').label).toBe('Esc')
    expect(describe('KC_BSPACE', 'mac').label).toBe('⌫')
    expect(describe('KC_BSPACE', 'linux').label).toBe('Bksp')
    expect(describe('KC_ENTER', 'mac').label).toBe('↩')
    expect(describe('KC_ENTER', 'linux').label).toBe('Enter')
    expect(describe('KC_SPACE', 'mac').label).toBe('␣')
    expect(describe('KC_SPACE', 'linux').label).toBe('Space')
    expect(describe('KC_LSHIFT', 'mac').label).toBe('⇧')
    expect(describe('KC_LSHIFT', 'linux').label).toBe('Shift')
    expect(describe('KC_LCTRL', 'mac').label).toBe('⌃')
    expect(describe('KC_LCTRL', 'linux').label).toBe('Ctrl')
    expect(describe('KC_APPLICATION', 'linux').label).toBe('Menu')
  })

  it('renders shifted US symbols for shift+digit/punctuation on both OSes', () => {
    const baseChar: Record<string, string> = {
      KC_1: '1', KC_2: '2', KC_3: '3', KC_4: '4', KC_5: '5',
      KC_6: '6', KC_7: '7', KC_8: '8', KC_9: '9', KC_0: '0',
      KC_MINUS: '-', KC_EQUAL: '=', KC_LBRACKET: '[', KC_RBRACKET: ']',
      KC_BSLASH: '\\', KC_SCOLON: ';', KC_QUOTE: "'", KC_COMMA: ',',
      KC_DOT: '.', KC_SLASH: '/', KC_GRAVE: '`',
    }
    for (const [code, sym] of [
      ['KC_1', '!'], ['KC_2', '@'], ['KC_3', '#'], ['KC_4', '$'], ['KC_5', '%'],
      ['KC_6', '^'], ['KC_7', '&'], ['KC_8', '*'], ['KC_9', '('], ['KC_0', ')'],
      ['KC_MINUS', '_'], ['KC_EQUAL', '+'], ['KC_LBRACKET', '{'], ['KC_RBRACKET', '}'],
      ['KC_BSLASH', '|'], ['KC_SCOLON', ':'], ['KC_QUOTE', '"'], ['KC_COMMA', '<'],
      ['KC_DOT', '>'], ['KC_SLASH', '?'], ['KC_GRAVE', '~'],
    ] as [string, string][]) {
      const mac = describeAction(shortcutEntry(['shift'], code), { os: 'mac', snapshot: null, profile: null, layer: 0, row: 0, col: 0 })
      expect(mac.label).toBe(sym)
      expect(mac.sub).toBe(`⇧${sym}`)
      const linux = describeAction(shortcutEntry(['shift'], code), { os: 'linux', snapshot: null, profile: null, layer: 0, row: 0, col: 0 })
      expect(linux.label).toBe(sym)
      expect(linux.sub).toBe(`Shift+${baseChar[code]}`)
    }
  })

  it('renders keypad keys with a keypad sub-label', () => {
    for (const [code, glyph] of [
      ['KC_KP_PLUS', '+'], ['KC_KP_ASTERISK', '*'], ['KC_KP_SLASH', '/'],
      ['KC_KP_MINUS', '-'], ['KC_KP_DOT', '.'], ['KC_KP_5', '5'], ['KC_KP_0', '0'],
    ] as [string, string][]) {
      const d = describe(code, 'linux')
      expect(d.label).toBe(glyph)
      expect(d.sub).toBe('keypad')
      expect(d.kind).toBe('key')
    }
  })

  it('leaves plain-key sub-labels empty on both OSes', () => {
    for (const code of ['KC_Q', 'KC_ESCAPE', 'KC_SCOLON', 'KC_APPLICATION', 'KC_UP', 'KC_LEFT', 'KC_TAB', 'KC_SPACE']) {
      expect(describe(code, 'mac').sub).toBe('')
      expect(describe(code, 'linux').sub).toBe('')
    }
  })

  it('keeps an explanatory sub only for mac glyph-only keys', () => {
    expect(describe('KC_ENTER', 'mac').sub).toBe('Enter')
    expect(describe('KC_BSPACE', 'mac').sub).toBe('Delete')
    expect(describe('KC_ENTER', 'linux').sub).toBe('')
    expect(describe('KC_BSPACE', 'linux').sub).toBe('')
    expect(describe('KC_LSHIFT', 'mac').sub).toBe('Shift')
    expect(describe('KC_LCTRL', 'mac').sub).toBe('Control')
    expect(describe('KC_LALT', 'mac').sub).toBe('Option')
    expect(describe('KC_LGUI', 'mac').sub).toBe('Command')
    expect(describe('KC_RGUI', 'mac').sub).toBe('Command')
    expect(describe('KC_LGUI', 'linux').sub).toBe('')
    expect(describe('KC_LSHIFT', 'linux').sub).toBe('')
  })

  it('renders minipeg48 fixture keys compactly on linux', () => {
    const snap = minipegSnapshot()
    const menu = describeAction(
      snap.keymap[0][3][10],
      { os: 'linux', snapshot: snap, profile: fixtureProfile(), layer: 0, row: 3, col: 10 },
    )
    expect(menu.kind).toBe('key')
    expect(menu.label).toBe('Menu')
    const slash = describeAction(
      snap.keymap[0][2][10],
      { os: 'linux', snapshot: snap, profile: fixtureProfile(), layer: 0, row: 2, col: 10 },
    )
    expect(slash.label).toBe('/')
    const excl = describeAction(
      snap.keymap[1][0][1],
      { os: 'linux', snapshot: snap, profile: fixtureProfile(), layer: 1, row: 0, col: 1 },
    )
    expect(excl.kind).toBe('shortcut')
    expect(excl.label).toBe('!')
    const rawCheck = snap.keymap[0][3][7]
    expect(rawCheck.raw).toBe(0x5221)
    expect(rawCheck.action).toEqual({ kind: 'layer', op: 'MO', layer: 1 })
    const to2 = snap.keymap[0][3][11]
    expect(to2.raw).toBe(0x5202)
    expect(to2.action).toEqual({ kind: 'layer', op: 'TO', layer: 2 })
  })
})

describe('compact icon mapping', () => {
  function keyEntry(code: string): KeyEntry {
    return { raw: 0, qmk: code, action: { kind: 'key', code } }
  }

  function shortcutEntry(mods: Mod[], code: string): KeyEntry {
    return { raw: 0, qmk: '', action: { kind: 'shortcut', mods: { mods, right: false }, code } }
  }

  function describe(entry: KeyEntry, os: 'mac' | 'linux', p: typeof profile | null = null) {
    return describeAction(entry, { os, snapshot, profile: p, layer: 0, row: 0, col: 0 })
  }

  it('maps plain keys with a recognizable symbol to that symbol', () => {
    const cases: [string, string][] = [
      ['KC_ENTER', 'corner-down-left'],
      ['KC_BSPACE', 'delete'],
      ['KC_LEFT', 'arrow-left'],
      ['KC_RIGHT', 'arrow-right'],
      ['KC_UP', 'arrow-up'],
      ['KC_DOWN', 'arrow-down'],
      ['KC_HOME', 'home'],
      ['KC_LGUI', 'command'],
    ]
    for (const [code, icon] of cases) {
      for (const os of ['mac', 'linux'] as const) {
        const d = describe(keyEntry(code), os)
        expect(d.icon).toBe(icon)
        expect(resolveIcon(d.icon)).not.toBeNull()
        expect(resolveCompactIcon(d.icon, d.iconCustom ?? false)).not.toBeNull()
      }
    }
  })

  it('keeps the label for plain keys with no clear symbol', () => {
    for (const code of ['KC_TAB', 'KC_ESCAPE', 'KC_CAPSLOCK', 'KC_PGUP', 'KC_DELETE', 'KC_SPACE']) {
      const d = describe(keyEntry(code), 'linux')
      expect(d.icon).toBeNull()
      expect(d.label).not.toBe('—')
    }
  })

  it('maps media keys to transport symbols that resolve', () => {
    const cases: [string, string][] = [
      ['KC_MPLY', 'play'],
      ['KC_MNXT', 'skip-forward'],
      ['KC_MPRV', 'skip-back'],
      ['KC_MSTP', 'square'],
      ['KC_VOLU', 'volume-2'],
      ['KC_VOLD', 'volume-1'],
      ['KC_MUTE', 'volume-x'],
      ['KC_BRIU', 'sun'],
      ['KC_BRID', 'sun-dim'],
    ]
    for (const [code, icon] of cases) {
      const d = describe(keyEntry(code), 'linux')
      expect(d.kind).toBe('media')
      expect(d.icon).toBe(icon)
      expect(resolveCompactIcon(d.icon, d.iconCustom ?? false)).not.toBeNull()
    }
  })

  it('keeps the shared mouse pointer out of compact keys', () => {
    const d = describe(keyEntry('KC_MS_U'), 'linux')
    expect(d.icon).toBe('mouse-pointer-2')
    expect(resolveIcon(d.icon)).not.toBeNull()
    expect(resolveCompactIcon(d.icon, d.iconCustom ?? false)).toBeNull()
    expect(d.label).toBe('Mouse ↑')
  })

  it('maps redo, new tab, and close tab shortcuts to resolving icons', () => {
    const redoLinux = describe(shortcutEntry(['ctrl', 'shift'], 'KC_Z'), 'linux')
    expect(redoLinux.label).toBe('Redo')
    expect(redoLinux.icon).toBe('redo-2')
    expect(resolveCompactIcon(redoLinux.icon)).not.toBeNull()

    const redoMac = describe(shortcutEntry(['shift', 'gui'], 'KC_Z'), 'mac')
    expect(redoMac.icon).toBe('redo-2')

    for (const os of ['mac', 'linux'] as const) {
      const mod: Mod = os === 'mac' ? 'gui' : 'ctrl'
      const newTab = describe(shortcutEntry([mod], 'KC_T'), os)
      expect(newTab.icon).toBe('plus')
      const closeTab = describe(shortcutEntry([mod], 'KC_W'), os)
      expect(closeTab.icon).toBe('x')
    }
  })

  it('marks a profile icon as custom so it wins in compact keys', () => {
    const withIcon = { ...profile, keys: { '0:0,0': { label: 'Mouse', icon: 'mouse-pointer-2', raw: 0x1806 } } }
    const d = describe(entryAt(0, 0, 0), 'mac', withIcon)
    expect(d.icon).toBe('mouse-pointer-2')
    expect(d.iconCustom).toBe(true)
    expect(resolveCompactIcon(d.icon, d.iconCustom ?? false)).not.toBeNull()

    const plain = describe(entryAt(0, 0, 0), 'mac', profile)
    expect(plain.iconCustom).toBeFalsy()
    expect(plain.icon).toBe('copy')
  })

  it('falls back to the label for an unknown custom icon', () => {
    const withBadIcon = { ...profile, keys: { '0:0,0': { label: 'Copy', icon: 'not-a-real-icon', raw: 0x1806 } } }
    const d = describe(entryAt(0, 0, 0), 'mac', withBadIcon)
    expect(d.iconCustom).toBe(true)
    expect(resolveCompactIcon(d.icon, d.iconCustom ?? false)).toBeNull()
    expect(d.label).toBe('Copy')
  })

  it('gives layer keys a short op and target label for compact keys', () => {
    const moEntry: KeyEntry = { raw: 0x5221, qmk: 'MO(1)', action: { kind: 'layer', op: 'MO', layer: 1 } }
    const mo = describe(moEntry, 'mac')
    expect(mo.label).toBe('Hold → Layer 1')
    expect(mo.compactLabel).toBe('MO1')
    expect(mo.icon).toBe('layers')
    expect(resolveCompactIcon(mo.icon, mo.iconCustom ?? false)).toBeNull()

    const toEntry: KeyEntry = { raw: 0x5202, qmk: 'TO(2)', action: { kind: 'layer', op: 'TO', layer: 2 } }
    const to = describe(toEntry, 'mac')
    expect(to.compactLabel).toBe('TO2')
    expect(to.compactLabel).not.toBe(mo.compactLabel)

    const lmEntry: KeyEntry = {
      raw: 0,
      qmk: 'LM(1)',
      action: { kind: 'layerMod', layer: 1, mods: { mods: ['ctrl'], right: false } },
    }
    const lm = describe(lmEntry, 'linux')
    expect(lm.compactLabel).toBe('LM1')
    expect(resolveCompactIcon(lm.icon, lm.iconCustom ?? false)).toBeNull()
  })

  it('lets a custom layers icon win over the short layer text', () => {
    const moEntry: KeyEntry = { raw: 0x5221, qmk: 'MO(1)', action: { kind: 'layer', op: 'MO', layer: 1 } }
    const withIcon = { ...profile, keys: { '0:0,0': { label: null, icon: 'layers', raw: 0x5221 } } }
    const d = describe(moEntry, 'mac', withIcon)
    expect(d.icon).toBe('layers')
    expect(d.iconCustom).toBe(true)
    expect(resolveCompactIcon(d.icon, d.iconCustom ?? false)).not.toBeNull()
  })

  it('lets a custom label replace the short compact layer text', () => {
    const withLabel = { ...profile, keys: { '1:3,3': { label: 'Home base', icon: null, raw: 0x5200 } } }
    const d = describeAction(entryAt(1, 3, 3), { os: 'mac', snapshot, profile: withLabel, layer: 1, row: 3, col: 3 })
    expect(d.label).toBe('Home base')
    expect(d.compactLabel).toBeUndefined()
  })
})
