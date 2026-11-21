import type {
  Action,
  Combo,
  EncoderEntry,
  KeyEntry,
  MacroStep,
  Mod,
  ModSet,
  Profile,
  Snapshot,
  TapDance,
} from './types'

const NONE: Action = { kind: 'none' }
const TRNS: Action = { kind: 'transparent' }

const NO_ENTRY: KeyEntry = { raw: 0, qmk: 'KC_NO', action: NONE }
const TRNS_ENTRY: KeyEntry = { raw: 0x0001, qmk: 'KC_TRNS', action: TRNS }

export const EMPTY_COMBO: Combo = { keys: [], output: NO_ENTRY }

function shortcut(mods: Mod[], right: boolean, code: string, raw: number): KeyEntry {
  const modset: ModSet = { mods, right }
  const side = right ? 'R' : 'L'
  const names: Record<Mod, string> = { ctrl: 'CTRL', shift: 'SHIFT', alt: 'ALT', gui: 'GUI' }
  let qmk = code
  for (const m of [...mods].reverse()) qmk = `${side}${names[m]}(${qmk})`
  return { raw, qmk, action: { kind: 'shortcut', mods: modset, code } }
}

function key(code: string, raw: number): KeyEntry {
  return { raw, qmk: code, action: { kind: 'key', code } }
}

function layer(op: 'MO' | 'TG' | 'TO' | 'DF' | 'OSL' | 'TT', layer_: number, raw: number): KeyEntry {
  return { raw, qmk: `${op}(${layer_})`, action: { kind: 'layer', op, layer: layer_ } }
}

function macro(index: number, raw: number): KeyEntry {
  return { raw, qmk: `M${index}`, action: { kind: 'macro', index } }
}

function buildLayer(entries: KeyEntry[]): KeyEntry[][] {
  const grid: KeyEntry[][] = []
  for (let r = 0; r < 4; r++) grid.push(entries.slice(r * 4, r * 4 + 4))
  return grid
}

const L0_ENTRIES: KeyEntry[] = [
  shortcut(['gui'], true, 'KC_C', 0x1806),
  shortcut(['gui'], false, 'KC_V', 0x0819),
  shortcut(['gui'], false, 'KC_ENTER', 0x0828),
  NO_ENTRY,
  macro(0, 0x7700),
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
  NO_ENTRY,
]

const L1_ENTRIES: KeyEntry[] = [
  shortcut(['shift'], false, 'KC_LGUI', 0x02e3),
  key('KC_LGUI', 0x00e3),
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  TRNS_ENTRY,
  layer('TO', 0, 0x5200),
]

const TRNS_LAYER: KeyEntry[][] = buildLayer(Array.from({ length: 16 }, () => TRNS_ENTRY))

function downUp(code: string, type: 'down' | 'up'): MacroStep {
  return { type, code }
}

const MACROS: MacroStep[][] = [
  [
    downUp('KC_LGUI', 'down'),
    downUp('KC_LALT', 'down'),
    downUp('KC_3', 'down'),
    downUp('KC_LGUI', 'up'),
    downUp('KC_LALT', 'up'),
    downUp('KC_3', 'up'),
  ],
  [
    downUp('KC_LSHIFT', 'down'),
    downUp('KC_LGUI', 'down'),
    downUp('KC_V', 'down'),
    downUp('KC_LSHIFT', 'up'),
    downUp('KC_LGUI', 'up'),
    downUp('KC_V', 'up'),
  ],
  ...Array.from({ length: 14 }, (): MacroStep[] => []),
]

const TD0_TAP = shortcut(['gui'], false, 'KC_C', 0x0806)
const TD0_DOUBLE = shortcut(['gui'], false, 'KC_V', 0x0819)
const TD1_TAP = shortcut(['gui'], false, 'KC_Z', 0x081d)
const TD1_DOUBLE = shortcut(['shift', 'gui'], false, 'KC_Z', 0x0a1d)
const TD2_TAP = shortcut(['gui'], false, 'KC_A', 0x0804)
const TD2_DOUBLE = shortcut(['shift', 'gui'], false, 'KC_A', 0x0a04)

function tapDance(onTap: KeyEntry, onDoubleTap: KeyEntry, term: number): TapDance {
  return { onTap, onHold: NO_ENTRY, onDoubleTap, onTapHold: NO_ENTRY, tappingTerm: term }
}

const TAP_DANCES: TapDance[] = [
  tapDance(TD0_TAP, TD0_DOUBLE, 100),
  tapDance(TD1_TAP, TD1_DOUBLE, 200),
  tapDance(TD2_TAP, TD2_DOUBLE, 200),
  tapDance(NO_ENTRY, NO_ENTRY, 200),
  tapDance(NO_ENTRY, NO_ENTRY, 200),
  tapDance(NO_ENTRY, NO_ENTRY, 200),
  tapDance(NO_ENTRY, NO_ENTRY, 200),
  tapDance(NO_ENTRY, NO_ENTRY, 200),
]

const IDLE_ENCODER: EncoderEntry = { ccw: NO_ENTRY, cw: NO_ENTRY }
const TRNS_ENCODER: EncoderEntry = { ccw: TRNS_ENTRY, cw: TRNS_ENTRY }

export function fixtureSnapshot(): Snapshot {
  return {
    uid: '8c1d617d16ad4e18',
    name: 'kowgary16',
    viaProtocol: 9,
    vialProtocol: 6,
    rows: 4,
    cols: 4,
    layerCount: 10,
    keymap: [
      buildLayer(L0_ENTRIES),
      buildLayer(L1_ENTRIES),
      TRNS_LAYER,
      TRNS_LAYER,
      TRNS_LAYER,
      TRNS_LAYER,
      TRNS_LAYER,
      TRNS_LAYER,
      TRNS_LAYER,
      TRNS_LAYER,
    ],
    encoders: [
      [IDLE_ENCODER],
      [IDLE_ENCODER],
      [TRNS_ENCODER],
      [TRNS_ENCODER],
      [TRNS_ENCODER],
      [TRNS_ENCODER],
      [TRNS_ENCODER],
      [TRNS_ENCODER],
      [TRNS_ENCODER],
      [TRNS_ENCODER],
    ],
    macroCount: 16,
    macroBufferSize: 347,
    macros: MACROS,
    tapDances: TAP_DANCES,
    combos: Array.from({ length: 8 }, () => EMPTY_COMBO),
  }
}

export function fixtureProfile(): Profile {
  return {
    version: 1,
    deviceUid: '8c1d617d16ad4e18',
    layers: [
      { name: 'Base', color: '#7c8cff' },
      { name: 'Layer 1', color: '#2dd4bf' },
      { name: 'Layer 2', color: '#f5b84a' },
      { name: 'Layer 3', color: '#f472b6' },
      { name: 'Layer 4', color: '#60a5fa' },
      { name: 'Layer 5', color: '#a3e635' },
      { name: 'Layer 6', color: '#fb923c' },
      { name: 'Layer 7', color: '#c084fc' },
      { name: 'Layer 8', color: '#22d3ee' },
      { name: 'Layer 9', color: '#f87171' },
    ],
    keys: {},
    macroNames: {},
  }
}

function mk(code: string, raw: number): KeyEntry {
  return { raw, qmk: code, action: { kind: 'key', code } }
}

const MPIEG_L0: [string, number][][] = [
  [
    ['KC_ESCAPE', 0x29], ['KC_Q', 0x14], ['KC_W', 0x1a], ['KC_F', 0x09], ['KC_P', 0x13],
    ['KC_G', 0x0a], ['KC_J', 0x0d], ['KC_L', 0x0f], ['KC_U', 0x18], ['KC_Y', 0x1c],
    ['KC_SCOLON', 0x33], ['KC_BSPACE', 0x2a],
  ],
  [
    ['KC_TAB', 0x2b], ['KC_A', 0x04], ['KC_R', 0x15], ['KC_S', 0x16], ['KC_T', 0x17],
    ['KC_D', 0x07], ['KC_H', 0x0b], ['KC_N', 0x11], ['KC_E', 0x08], ['KC_I', 0x0c],
    ['KC_O', 0x12], ['KC_ENTER', 0x28],
  ],
  [
    ['KC_LSHIFT', 0xe1], ['KC_Z', 0x1d], ['KC_X', 0x1b], ['KC_C', 0x06], ['KC_V', 0x19],
    ['KC_B', 0x05], ['KC_K', 0x0e], ['KC_M', 0x10], ['KC_COMMA', 0x36], ['KC_DOT', 0x37],
    ['KC_SLASH', 0x38], ['KC_QUOTE', 0x34],
  ],
  [
    ['KC_LCTRL', 0xe0], ['KC_LGUI', 0xe3], ['KC_LEFT', 0x50], ['KC_RIGHT', 0x4f],
    ['KC_LALT', 0xe2], ['KC_SPACE', 0x2c], ['KC_SPACE', 0x2c], ['MO1', 0x5221],
    ['KC_UP', 0x52], ['KC_DOWN', 0x51], ['KC_APPLICATION', 0x65], ['TO2', 0x5202],
  ],
]

const MPIEG_L1: [string, number][][] = [
  [
    ['KC_GRAVE', 0x35], ['LS1', 0x021e], ['LS2', 0x021f], ['LS3', 0x0220], ['LS4', 0x0221],
    ['LS5', 0x0222], ['LS6', 0x0223], ['LS7', 0x0224], ['LS8', 0x0225], ['LS9', 0x0226],
    ['LS0', 0x0227], ['KC_DELETE', 0x4c],
  ],
  [
    ['KC_TAB', 0x2b], ['KC_1', 0x1e], ['KC_2', 0x1f], ['KC_3', 0x20], ['KC_4', 0x21],
    ['KC_5', 0x22], ['KC_6', 0x23], ['KC_7', 0x24], ['KC_8', 0x25], ['KC_9', 0x26],
    ['KC_0', 0x27], ['KC_MPLY', 0xe8],
  ],
  [
    ['KC_LSHIFT', 0xe1], ['KC_KP_PLUS', 0x57], ['KC_MINUS', 0x2d], ['KC_KP_ASTERISK', 0x55],
    ['KC_KP_SLASH', 0x54], ['KC_DOT', 0x37], ['KC_EQUAL', 0x2e], ['LS9', 0x0226],
    ['LS0', 0x0227], ['KC_BSLASH', 0x31], ['KC_MPRV', 0xea], ['KC_MNXT', 0xe9],
  ],
  [
    ['KC_LCTRL', 0xe0], ['KC_HOME', 0x4a], ['KC_END', 0x4d], ['KC_PGUP', 0x4b],
    ['KC_PGDOWN', 0x4e], ['TRNS', 0x0001], ['TRNS', 0x0001], ['TRNS', 0x0001],
    ['LS9', 0x0226], ['LS0', 0x0227], ['KC_LBRACKET', 0x2f], ['KC_RBRACKET', 0x30],
  ],
]

function mpEntry(cell: [string, number]): KeyEntry {
  const [tag, raw] = cell
  if (tag === 'TRNS') return TRNS_ENTRY
  if (tag === 'MO1') return layer('MO', 1, 0x5221)
  if (tag === 'TO2') return layer('TO', 2, 0x5202)
  if (tag.startsWith('LS')) {
    const digit = tag === 'LS0' ? 'KC_0' : `KC_${tag.slice(2)}`
    return shortcut(['shift'], false, digit, raw)
  }
  return mk(tag, raw)
}

function mpLayer(rows: [string, number][][]): KeyEntry[][] {
  return rows.map((row) => row.map(mpEntry))
}

export function minipegSnapshot(): Snapshot {
  const empty: KeyEntry[][] = Array.from({ length: 4 }, () =>
    Array.from({ length: 12 }, () => TRNS_ENTRY),
  )
  return {
    uid: '24a02dc8933511ee',
    name: 'minipeg48',
    viaProtocol: 9,
    vialProtocol: 6,
    rows: 4,
    cols: 12,
    layerCount: 6,
    keymap: [mpLayer(MPIEG_L0), mpLayer(MPIEG_L1), empty, empty, empty, empty],
    encoders: [],
    macroCount: 16,
    macroBufferSize: 131,
    macros: Array.from({ length: 16 }, (): MacroStep[] => []),
    tapDances: Array.from({ length: 8 }, () => tapDance(NO_ENTRY, NO_ENTRY, 200)),
    combos: Array.from({ length: 8 }, () => EMPTY_COMBO),
  }
}

export function minipegProfile(): Profile {
  return {
    version: 1,
    deviceUid: '24a02dc8933511ee',
    layers: [
      { name: 'Base', color: '#7c8cff' },
      { name: 'Layer 1', color: '#2dd4bf' },
      { name: 'Layer 2', color: '#f5b84a' },
      { name: 'Layer 3', color: '#f472b6' },
      { name: 'Layer 4', color: '#60a5fa' },
      { name: 'Layer 5', color: '#a3e635' },
      { name: 'Layer 6', color: '#fb923c' },
      { name: 'Layer 7', color: '#c084fc' },
      { name: 'Layer 8', color: '#22d3ee' },
      { name: 'Layer 9', color: '#f87171' },
    ],
    keys: {},
    macroNames: {},
  }
}
