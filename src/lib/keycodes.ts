import { ref } from 'vue'
import type { KeycodeInfo } from './types'
import { keycodeCatalog } from './api'

export const catalog = ref<KeycodeInfo[]>([])

let loadPromise: Promise<KeycodeInfo[]> | null = null

const aliasToCanonical = new Map<string, string>()

const STATIC_ALIASES: Record<string, string> = {
  KC_ENT: 'KC_ENTER',
  KC_ESC: 'KC_ESCAPE',
  KC_BSPC: 'KC_BSPACE',
  KC_SPC: 'KC_SPACE',
  KC_DEL: 'KC_DELETE',
  KC_INS: 'KC_INSERT',
  KC_PGDN: 'KC_PGDOWN',
  KC_RGHT: 'KC_RIGHT',
  KC_CAPS: 'KC_CAPSLOCK',
  KC_PSCR: 'KC_PSCREEN',
  KC_SCRL: 'KC_SCROLLLOCK',
  KC_LCTL: 'KC_LCTRL',
  KC_LSFT: 'KC_LSHIFT',
  KC_LOPT: 'KC_LALT',
  KC_LCMD: 'KC_LGUI',
  KC_LWIN: 'KC_LGUI',
  KC_RCTL: 'KC_RCTRL',
  KC_RSFT: 'KC_RSHIFT',
  KC_ALGR: 'KC_RALT',
  KC_RCMD: 'KC_RGUI',
  KC_RWIN: 'KC_RGUI',
  KC_AUDIO_MUTE: 'KC_MUTE',
  KC_P1: 'KC_KP_1',
  KC_P2: 'KC_KP_2',
  KC_P3: 'KC_KP_3',
  KC_P4: 'KC_KP_4',
  KC_P5: 'KC_KP_5',
  KC_P6: 'KC_KP_6',
  KC_P7: 'KC_KP_7',
  KC_P8: 'KC_KP_8',
  KC_P9: 'KC_KP_9',
  KC_P0: 'KC_KP_0',
  KC_LBRC: 'KC_LBRACKET',
  KC_RBRC: 'KC_RBRACKET',
  KC_BSLS: 'KC_BSLASH',
  KC_SCLN: 'KC_SCOLON',
  KC_QUOT: 'KC_QUOTE',
  KC_GRV: 'KC_GRAVE',
  KC_COMM: 'KC_COMMA',
  KC_SLSH: 'KC_SLASH',
  KC_MINS: 'KC_MINUS',
  KC_EQL: 'KC_EQUAL',
  KC_NUBS: 'KC_NONUS_BACKSLASH',
  KC_NUHS: 'KC_NONUS_HASH',
}

export function canonical(name: string): string {
  if (!name) return name
  const upper = name.toUpperCase()
  const stat = STATIC_ALIASES[upper]
  if (stat) return stat
  const mapped = aliasToCanonical.get(upper)
  if (mapped) return mapped
  return name
}

export function loadCatalog(): Promise<KeycodeInfo[]> {
  if (loadPromise) return loadPromise
  loadPromise = keycodeCatalog().then((list) => {
    catalog.value = list
    for (const info of list) {
      aliasToCanonical.set(info.qmk.toUpperCase(), info.qmk)
      for (const alias of info.aliases) {
        const up = alias.toUpperCase()
        if (up.startsWith('KC_') && !aliasToCanonical.has(up)) {
          aliasToCanonical.set(up, info.qmk)
        }
      }
    }
    return list
  })
  return loadPromise
}

const DOM_CODES: Record<string, string> = buildDomCodes()

function buildDomCodes(): Record<string, string> {
  const map: Record<string, string> = {}
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'
  for (let i = 0; i < 26; i++) map[`Key${letters[i]}`] = `KC_${letters[i]}`
  const digits: Record<string, string> = { '1': '1', '2': '2', '3': '3', '4': '4', '5': '5', '6': '6', '7': '7', '8': '8', '9': '9', '0': '0' }
  for (const [d, k] of Object.entries(digits)) map[`Digit${d}`] = `KC_${k}`
  map.Enter = 'KC_ENTER'
  map.NumpadEnter = 'KC_ENTER'
  map.Backspace = 'KC_BSPACE'
  map.Escape = 'KC_ESCAPE'
  map.Space = 'KC_SPACE'
  map.Tab = 'KC_TAB'
  map.ArrowLeft = 'KC_LEFT'
  map.ArrowRight = 'KC_RIGHT'
  map.ArrowUp = 'KC_UP'
  map.ArrowDown = 'KC_DOWN'
  map.Delete = 'KC_DELETE'
  map.Insert = 'KC_INSERT'
  map.Home = 'KC_HOME'
  map.End = 'KC_END'
  map.PageUp = 'KC_PGUP'
  map.PageDown = 'KC_PGDOWN'
  map.CapsLock = 'KC_CAPSLOCK'
  map.PrintScreen = 'KC_PSCREEN'
  map.ScrollLock = 'KC_SCROLLLOCK'
  map.Pause = 'KC_PAUSE'
  map.ContextMenu = 'KC_MENU'
  map.Minus = 'KC_MINUS'
  map.Equal = 'KC_EQUAL'
  map.BracketLeft = 'KC_LBRACKET'
  map.BracketRight = 'KC_RBRACKET'
  map.Backslash = 'KC_BSLASH'
  map.Semicolon = 'KC_SCOLON'
  map.Quote = 'KC_QUOTE'
  map.Backquote = 'KC_GRAVE'
  map.Comma = 'KC_COMMA'
  map.Period = 'KC_DOT'
  map.Slash = 'KC_SLASH'
  map.IntlBackslash = 'KC_NONUS_BACKSLASH'
  map.ControlLeft = 'KC_LCTRL'
  map.ShiftLeft = 'KC_LSHIFT'
  map.AltLeft = 'KC_LALT'
  map.MetaLeft = 'KC_LGUI'
  map.ControlRight = 'KC_RCTRL'
  map.ShiftRight = 'KC_RSHIFT'
  map.AltRight = 'KC_RALT'
  map.MetaRight = 'KC_RGUI'
  const numpad: Record<string, string> = {
    Numpad0: 'KC_KP_0', Numpad1: 'KC_KP_1', Numpad2: 'KC_KP_2', Numpad3: 'KC_KP_3',
    Numpad4: 'KC_KP_4', Numpad5: 'KC_KP_5', Numpad6: 'KC_KP_6', Numpad7: 'KC_KP_7',
    Numpad8: 'KC_KP_8', Numpad9: 'KC_KP_9', NumpadAdd: 'KC_KP_PLUS',
    NumpadSubtract: 'KC_KP_MINUS', NumpadMultiply: 'KC_KP_ASTERISK',
    NumpadDivide: 'KC_KP_SLASH', NumpadDecimal: 'KC_KP_DOT',
  }
  for (const [dom, kc] of Object.entries(numpad)) map[dom] = kc
  for (let i = 1; i <= 24; i++) map[`F${i}`] = `KC_F${i}`
  return map
}

export function domCodeToKeycode(code: string): string | null {
  return DOM_CODES[code] ?? null
}
