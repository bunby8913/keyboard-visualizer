import type { Action, KeyEntry, MacroStep, Mod, Profile, Snapshot } from './types'
import { canonical } from './keycodes'

export type Os = 'mac' | 'linux'

export type KeyKind =
  | 'key'
  | 'shortcut'
  | 'macro'
  | 'layer'
  | 'media'
  | 'mouse'
  | 'tapDance'
  | 'empty'
  | 'transparent'
  | 'modifier'
  | 'other'

export interface DescribeCtx {
  os: Os
  snapshot: Snapshot | null
  profile: Profile | null
  layer: number
  row: number
  col: number
}

export interface KeyDescription {
  kind: KeyKind
  label: string
  sub: string
  icon: string | null
  /** True when a profile key meta set the icon. Custom icons win in compact keys. */
  iconCustom?: boolean
  /** Short text for compact keys, e.g. MO1, TO2, or M0. The full label stays in title/aria. */
  compactLabel?: string
}

const MOD_ORDER: Mod[] = ['ctrl', 'alt', 'shift', 'gui']

const MAC_GLYPHS: Record<Mod, string> = { ctrl: '⌃', alt: '⌥', shift: '⇧', gui: '⌘' }
const LINUX_NAMES: Record<Mod, string> = { ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', gui: 'Super' }

const MEDIA_CODES = new Set([
  'KC_MPLY', 'KC_MNXT', 'KC_MPRV', 'KC_MSTP', 'KC_VOLU', 'KC_VOLD', 'KC_MUTE', 'KC_BRIU', 'KC_BRID',
])
const MOUSE_CODES = new Set([
  'KC_MS_U', 'KC_MS_D', 'KC_MS_L', 'KC_MS_R', 'KC_BTN1', 'KC_BTN2', 'KC_BTN3',
  'KC_WH_U', 'KC_WH_D', 'KC_WH_L', 'KC_WH_R',
])
const MODIFIER_CODES = new Set([
  'KC_LCTRL', 'KC_RCTRL', 'KC_LSHIFT', 'KC_RSHIFT', 'KC_LALT', 'KC_RALT', 'KC_LGUI', 'KC_RGUI',
  'KC_HYPR', 'KC_MEH',
])

export function isMediaKey(code: string): boolean {
  return MEDIA_CODES.has(canonical(code))
}

export function isMouseKey(code: string): boolean {
  return MOUSE_CODES.has(canonical(code))
}

const KEY_NAMES: Record<string, [string] | [string, string]> = {
  KC_ENTER: ['↩', 'Enter'],
  KC_BSPACE: ['⌫', 'Bksp'],
  KC_TAB: ['⇥', 'Tab'],
  KC_ESCAPE: ['Esc', 'Esc'],
  KC_SPACE: ['␣', 'Space'],
  KC_LEFT: ['←', 'Left'],
  KC_RIGHT: ['→', 'Right'],
  KC_UP: ['↑', 'Up'],
  KC_DOWN: ['↓', 'Down'],
  KC_LGUI: ['⌘', 'Super'],
  KC_RGUI: ['⌘', 'Super'],
  KC_LCTRL: ['⌃', 'Ctrl'],
  KC_RCTRL: ['⌃', 'Ctrl'],
  KC_LALT: ['⌥', 'Alt'],
  KC_RALT: ['⌥', 'Alt'],
  KC_LSHIFT: ['⇧', 'Shift'],
  KC_RSHIFT: ['⇧', 'Shift'],
  KC_APPLICATION: ['Menu', 'Menu'],
  KC_DELETE: ['⌦', 'Del'],
  KC_INSERT: ['Ins', 'Ins'],
  KC_HOME: ['Home', 'Home'],
  KC_END: ['End', 'End'],
  KC_PGUP: ['PgUp', 'PgUp'],
  KC_PGDOWN: ['PgDn', 'PgDn'],
  KC_PSCREEN: ['PrtSc', 'PrtSc'],
  KC_SCROLLLOCK: ['Scroll', 'Scroll'],
  KC_CAPSLOCK: ['Caps', 'Caps'],
  KC_MPLY: ['Play/Pause', 'Play/Pause'],
  KC_MNXT: ['Next', 'Next'],
  KC_MPRV: ['Prev', 'Prev'],
  KC_MSTP: ['Stop', 'Stop'],
  KC_VOLU: ['Vol+', 'Vol+'],
  KC_VOLD: ['Vol−', 'Vol−'],
  KC_MUTE: ['Mute', 'Mute'],
  KC_BRIU: ['Bright+', 'Bright+'],
  KC_BRID: ['Bright−', 'Bright−'],
  KC_MS_U: ['Mouse ↑', 'Mouse ↑'],
  KC_MS_D: ['Mouse ↓', 'Mouse ↓'],
  KC_MS_L: ['Mouse ←', 'Mouse ←'],
  KC_MS_R: ['Mouse →', 'Mouse →'],
  KC_BTN1: ['Click', 'Click'],
  KC_BTN2: ['R-Click', 'R-Click'],
  KC_SCOLON: [';', ';'],
  KC_QUOTE: ["'", "'"],
  KC_COMMA: [',', ','],
  KC_DOT: ['.', '.'],
  KC_SLASH: ['/', '/'],
  KC_GRAVE: ['`', '`'],
  KC_MINUS: ['-', '-'],
  KC_EQUAL: ['=', '='],
  KC_BSLASH: ['\\', '\\'],
  KC_LBRACKET: ['[', '['],
  KC_RBRACKET: [']', ']'],
}

const SHIFTED: Record<string, string> = {
  KC_1: '!',
  KC_2: '@',
  KC_3: '#',
  KC_4: '$',
  KC_5: '%',
  KC_6: '^',
  KC_7: '&',
  KC_8: '*',
  KC_9: '(',
  KC_0: ')',
  KC_MINUS: '_',
  KC_EQUAL: '+',
  KC_LBRACKET: '{',
  KC_RBRACKET: '}',
  KC_BSLASH: '|',
  KC_SCOLON: ':',
  KC_QUOTE: '"',
  KC_COMMA: '<',
  KC_DOT: '>',
  KC_SLASH: '?',
  KC_GRAVE: '~',
}

const KEYPAD_LABELS: Record<string, string> = {
  KC_KP_1: '1',
  KC_KP_2: '2',
  KC_KP_3: '3',
  KC_KP_4: '4',
  KC_KP_5: '5',
  KC_KP_6: '6',
  KC_KP_7: '7',
  KC_KP_8: '8',
  KC_KP_9: '9',
  KC_KP_0: '0',
  KC_KP_PLUS: '+',
  KC_KP_MINUS: '-',
  KC_KP_ASTERISK: '*',
  KC_KP_SLASH: '/',
  KC_KP_DOT: '.',
}

const MAC_KEY_SUBS: Record<string, string> = {
  KC_ENTER: 'Enter',
  KC_BSPACE: 'Delete',
}

const MAC_MOD_WORDS: Record<string, string> = {
  KC_LSHIFT: 'Shift',
  KC_RSHIFT: 'Shift',
  KC_LCTRL: 'Control',
  KC_RCTRL: 'Control',
  KC_LALT: 'Option',
  KC_RALT: 'Option',
  KC_LGUI: 'Command',
  KC_RGUI: 'Command',
}

const FRIENDLY: Record<Os, Record<string, [string, string | null]>> = {
  mac: {
    'gui|KC_C': ['Copy', 'copy'],
    'gui|KC_V': ['Paste', 'clipboard-paste'],
    'gui|KC_X': ['Cut', 'scissors'],
    'gui|KC_Z': ['Undo', 'undo-2'],
    'shift+gui|KC_Z': ['Redo', 'redo-2'],
    'gui|KC_A': ['Select all', null],
    'gui|KC_S': ['Save', 'save'],
    'gui|KC_F': ['Find', 'search'],
    'gui|KC_T': ['New tab', 'plus'],
    'gui|KC_W': ['Close tab', 'x'],
    'gui|KC_Q': ['Quit', null],
    'gui|KC_ENTER': ['Send', 'corner-down-left'],
    'shift+gui|KC_3': ['Screenshot', 'camera'],
    'shift+gui|KC_4': ['Screenshot area', 'camera'],
    'shift+gui|KC_5': ['Screen capture', 'camera'],
  },
  linux: {
    'ctrl|KC_C': ['Copy', 'copy'],
    'ctrl|KC_V': ['Paste', 'clipboard-paste'],
    'ctrl|KC_X': ['Cut', 'scissors'],
    'ctrl|KC_Z': ['Undo', 'undo-2'],
    'ctrl+shift|KC_Z': ['Redo', 'redo-2'],
    'ctrl|KC_A': ['Select all', null],
    'ctrl|KC_S': ['Save', 'save'],
    'ctrl|KC_F': ['Find', 'search'],
    'ctrl|KC_T': ['New tab', 'plus'],
    'ctrl|KC_W': ['Close tab', 'x'],
    'ctrl|KC_Q': ['Quit', null],
    'ctrl|KC_ENTER': ['Send', 'corner-down-left'],
  },
}

const MEDIA_ICONS: Record<string, string> = {
  KC_MPLY: 'play',
  KC_MNXT: 'skip-forward',
  KC_MPRV: 'skip-back',
  KC_MSTP: 'square',
  KC_VOLU: 'volume-2',
  KC_VOLD: 'volume-1',
  KC_MUTE: 'volume-x',
  KC_BRIU: 'sun',
  KC_BRID: 'sun-dim',
}

/*
 * Plain keys with a symbol that identifies the key on its own.
 * Ambiguous keys (Tab, Esc, Caps, PgUp, Del, ...) keep null and
 * show the label in compact keys.
 */
const KEY_ICONS: Record<string, string> = {
  KC_ENTER: 'corner-down-left',
  KC_BSPACE: 'delete',
  KC_LEFT: 'arrow-left',
  KC_RIGHT: 'arrow-right',
  KC_UP: 'arrow-up',
  KC_DOWN: 'arrow-down',
  KC_HOME: 'home',
}

const LAYER_LABELS: Record<string, (name: string) => string> = {
  MO: (n) => `Hold → ${n}`,
  TG: (n) => `Toggle ${n}`,
  TO: (n) => `Go to ${n}`,
  DF: (n) => `Default ${n}`,
  OSL: (n) => `Once ${n}`,
  TT: (n) => `Tap-toggle ${n}`,
}

export function detectOs(): Os {
  if (typeof navigator === 'undefined') return 'linux'
  return /Mac/i.test(navigator.userAgent) ? 'mac' : 'linux'
}

function modsIncluded(mods: Mod[]): Mod[] {
  return MOD_ORDER.filter((m) => mods.includes(m))
}

function modsKey(mods: Mod[]): string {
  return `${modsIncluded(mods).join('+')}|`
}

function macModsGlyphs(mods: Mod[]): string {
  return modsIncluded(mods)
    .map((m) => MAC_GLYPHS[m])
    .join('')
}

function linuxModsText(mods: Mod[], right: boolean): string {
  const r = right ? 'R' : ''
  return modsIncluded(mods)
    .map((m) => `${r}${LINUX_NAMES[m]}`)
    .join('+')
}

function codeName(code: string, os: Os): string {
  const pair = KEY_NAMES[code]
  if (pair) return os === 'mac' ? pair[0] : (pair[1] ?? pair[0])
  return code.replace(/^KC_/, '')
}

function fallbackLabel(code: string, os: Os): string {
  return codeName(code, os)
}

function describeKey(action: Extract<Action, { kind: 'key' }>, os: Os): KeyDescription {
  const code = canonical(action.code)
  if (MODIFIER_CODES.has(code)) {
    const name = fallbackLabel(code, os)
    const sub = os === 'mac' ? MAC_MOD_WORDS[code] ?? name : ''
    return { kind: 'modifier', label: name, sub, icon: code.includes('GUI') ? 'command' : null }
  }
  if (MEDIA_CODES.has(code)) {
    return { kind: 'media', label: fallbackLabel(code, os), sub: code.replace(/^KC_/, ''), icon: MEDIA_ICONS[code] ?? null }
  }
  if (MOUSE_CODES.has(code)) {
    return { kind: 'mouse', label: fallbackLabel(code, os), sub: code.replace(/^KC_/, ''), icon: 'mouse-pointer-2' }
  }
  const keypad = KEYPAD_LABELS[code]
  if (keypad) {
    return { kind: 'key', label: keypad, sub: 'keypad', icon: null }
  }
  const macSub = os === 'mac' ? MAC_KEY_SUBS[code] : undefined
  return { kind: 'key', label: fallbackLabel(code, os), sub: macSub ?? '', icon: KEY_ICONS[code] ?? null }
}

function describeShortcut(action: Extract<Action, { kind: 'shortcut' | 'modTap' }>, os: Os): KeyDescription {
  const { mods, right } = action.mods
  const code = canonical(action.code)
  const friendly = FRIENDLY[os][`${modsKey(mods)}${code}`]
  if (friendly) {
    const sub = os === 'mac' ? `${macModsGlyphs(mods)}${codeName(code, os)}` : `${right ? 'R' : ''}${linuxModsText(mods, false)}+${codeName(code, os)}`
    return { kind: 'shortcut', label: friendly[0], sub, icon: friendly[1] }
  }
  if (mods.length === 1 && mods[0] === 'shift') {
    const sym = SHIFTED[code]
    if (sym) {
      const sub = os === 'mac' ? `⇧${sym}` : `${right ? 'R' : ''}Shift+${codeName(code, os)}`
      return { kind: 'shortcut', label: sym, sub, icon: null }
    }
  }
  if (os === 'mac') {
    const combo = `${macModsGlyphs(mods)}${codeName(code, os)}`
    return { kind: 'shortcut', label: combo, sub: combo, icon: null }
  }
  const modsText = linuxModsText(mods, false)
  const label = modsText ? `${modsText}+${codeName(code, os)}` : codeName(code, os)
  const subMods = linuxModsText(mods, right)
  const sub = subMods ? `${subMods}+${codeName(code, os)}` : `${right ? 'R' : ''}${codeName(code, os)}`
  return { kind: 'shortcut', label, sub, icon: null }
}

function summarizeMacro(steps: MacroStep[] | undefined, os: Os): string {
  if (!steps || steps.length === 0) return ''
  const downs: string[] = []
  const ups: string[] = []
  let pureChord = true
  for (const step of steps) {
    if (step.type === 'down') downs.push(step.code)
    else if (step.type === 'up') ups.push(step.code)
    else pureChord = false
  }
  if (pureChord && downs.length > 0 && ups.length === downs.length && JSON.stringify([...downs].sort()) === JSON.stringify([...ups].sort())) {
    if (os === 'mac') {
      const chordGlyphs: Record<string, string> = {
        KC_LCTRL: '⌃', KC_LALT: '⌥', KC_LSHIFT: '⇧', KC_LGUI: '⌘',
        KC_RCTRL: '⌃', KC_RALT: '⌥', KC_RSHIFT: '⇧', KC_RGUI: '⌘',
      }
      return downs.map((code) => chordGlyphs[canonical(code)] ?? codeName(canonical(code), os)).join('')
    }
    return downs.map((code) => codeName(canonical(code), os)).join('+')
  }
  const text = steps.find((s) => s.type === 'text')
  if (text && 'text' in text) return text.text.slice(0, 12)
  const tap = steps.find((s) => s.type === 'tap')
  if (tap && 'code' in tap) return codeName(canonical(tap.code), os).slice(0, 12)
  return ''
}

function describeBase(entry: KeyEntry, ctx: Os | DescribeCtx, snapshot: Snapshot | null, profile: Profile | null): KeyDescription {
  const os: Os = typeof ctx === 'string' ? ctx : ctx.os
  const action = entry.action
  switch (action.kind) {
    case 'none':
      return { kind: 'empty', label: '—', sub: '', icon: null }
    case 'transparent':
      return { kind: 'transparent', label: '—', sub: '▽', icon: null }
    case 'key': {
      const base = describeKey(action, os)
      return base
    }
    case 'shortcut':
    case 'modTap':
      return describeShortcut(action, os)
    case 'oneShotMod': {
      const combo = os === 'mac' ? macModsGlyphs(action.mods.mods) : linuxModsText(action.mods.mods, action.mods.right)
      return { kind: 'modifier', label: combo || 'One-shot', sub: 'one-shot', icon: null }
    }
    case 'layer': {
      const name = profile?.layers[action.layer]?.name ?? `Layer ${action.layer}`
      const formatter = LAYER_LABELS[action.op]
      return {
        kind: 'layer',
        label: formatter(name),
        sub: `${action.op}(${action.layer})`,
        icon: 'layers',
        compactLabel: `${action.op}${action.layer}`,
      }
    }
    case 'layerTap': {
      const name = profile?.layers[action.layer]?.name ?? `Layer ${action.layer}`
      return { kind: 'layer', label: codeName(action.code, os), sub: `hold → ${name}`, icon: null }
    }
    case 'layerMod': {
      const name = profile?.layers[action.layer]?.name ?? `Layer ${action.layer}`
      const modsGlyphs = os === 'mac' ? macModsGlyphs(action.mods.mods) : linuxModsText(action.mods.mods, action.mods.right)
      return {
        kind: 'layer',
        label: `Hold → ${name}`,
        sub: `LM(${action.layer}) ${modsGlyphs}`.trim(),
        icon: 'layers',
        compactLabel: `LM${action.layer}`,
      }
    }
    case 'macro': {
      const customName = profile?.macroNames[String(action.index)]
      const label = customName ?? `Macro ${action.index}`
      return {
        kind: 'macro',
        label,
        sub: summarizeMacro(snapshot?.macros[action.index], os),
        icon: null,
        compactLabel: customName ? undefined : `M${action.index}`,
      }
    }
    case 'tapDance': {
      const td = snapshot?.tapDances[action.index]
      if (!td) return { kind: 'tapDance', label: `Tap-dance ${action.index}`, sub: '', icon: null }
      const inner = describeBase(td.onTap, os, snapshot, profile)
      return {
        kind: 'tapDance',
        label: inner.label,
        sub: `tap-dance ${action.index}`,
        icon: inner.icon,
        compactLabel: inner.compactLabel,
      }
    }
    case 'raw':
      return { kind: 'other', label: `0x${action.value.toString(16).toUpperCase().padStart(4, '0')}`, sub: 'raw', icon: null }
  }
}

export function mediaIconName(code: string): string | null {
  return MEDIA_ICONS[canonical(code)] ?? null
}

export function friendlyKeyName(code: string, os: Os): string {
  return codeName(canonical(code), os)
}

export function describeAction(entry: KeyEntry, ctx: DescribeCtx): KeyDescription {
  const base = describeBase(entry, ctx, ctx.snapshot, ctx.profile)
  const id = `${ctx.layer}:${ctx.row},${ctx.col}`
  const meta = ctx.profile?.keys[id]
  if (meta) {
    return {
      ...base,
      label: meta.label ?? base.label,
      icon: meta.icon ?? base.icon,
      iconCustom: meta.icon ? true : base.iconCustom,
      // A custom label replaces the short compact text too.
      compactLabel: meta.label ? undefined : base.compactLabel,
    }
  }
  return base
}

export { summarizeMacro }
