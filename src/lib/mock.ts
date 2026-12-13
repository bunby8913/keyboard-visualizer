import type {
  Action,
  ApplyReport,
  Change,
  DeviceStatus,
  KeyEntry,
  KeycodeInfo,
  LayerState,
  MacroStep,
  Mod,
  OpenWindows,
  Profile,
  Settings,
  Snapshot,
} from './types'
import { fixtureProfile, fixtureSnapshot, minipegProfile, minipegSnapshot } from './fixture'

type Listener = (payload: unknown) => void

const isNodeTestEnv = typeof window === 'undefined'

const MOCK_QUERY = isNodeTestEnv ? null : new URLSearchParams(window.location.search).get('mock')
const MOCK_STATE: 'searching' | 'permissionDenied' | 'error' | null =
  MOCK_QUERY === 'searching' || MOCK_QUERY === 'permissionDenied' || MOCK_QUERY === 'error' ? MOCK_QUERY : null
const MOCK_BOARD: 'kowgary16' | 'minipeg48' =
  MOCK_QUERY === 'minipeg48' || MOCK_QUERY === 'padletfw' ? 'minipeg48' : 'kowgary16'
const PADLET_FW = MOCK_QUERY === 'padletfw'
const SWITCH_MODE = MOCK_QUERY === 'switch'

let snapshot: Snapshot = MOCK_BOARD === 'minipeg48' ? minipegSnapshot() : fixtureSnapshot()
let profile: Profile = MOCK_BOARD === 'minipeg48' ? minipegProfile() : fixtureProfile()
let status: DeviceStatus = {
  state: 'connected',
  deviceName: snapshot.name,
  hidPath: '/dev/hidraw4',
  unlocked: PADLET_FW,
  padletFirmware: PADLET_FW,
  message: null,
}
let disconnected = false
let settings: Settings = {
  keyTextScale: 1,
  hudTextScale: 1,
  hudKeySize: 54,
  keyPressAnimation: true,
  keySounds: false,
  keySoundVolume: 35,
  hudShowMode: 'always',
  hudApps: [],
}

if (MOCK_STATE) {
  status = {
    state: MOCK_STATE,
    deviceName: snapshot.name,
    hidPath: MOCK_STATE === 'searching' ? null : '/dev/hidraw4',
    unlocked: PADLET_FW,
    padletFirmware: PADLET_FW,
    message:
      MOCK_STATE === 'permissionDenied'
        ? 'Permission denied opening /dev/hidraw4'
        : MOCK_STATE === 'error'
          ? 'HID write failed'
          : null,
  }
}
let layerState: LayerState = {
  active: 0,
  layerMask: 1,
  defaultLayer: 0,
  source: PADLET_FW ? 'firmware' : 'simulated',
}

const listeners = new Map<string, Set<Listener>>()

function emit(event: string, payload: unknown): void {
  const set = listeners.get(event)
  if (!set) return
  for (const fn of set) fn(payload)
}

function subscribe(event: string, listener: Listener): () => void {
  let set = listeners.get(event)
  if (!set) {
    set = new Set()
    listeners.set(event, set)
  }
  set.add(listener)
  return () => {
    set.delete(listener)
  }
}

function subscribeTyped<T>(event: string, handler: (payload: T) => void): () => void {
  return subscribe(event, (payload) => handler(payload as T))
}

function qmkOf(action: Action): string {
  switch (action.kind) {
    case 'none':
      return 'KC_NO'
    case 'transparent':
      return 'KC_TRNS'
    case 'key':
      return action.code
    case 'shortcut':
    case 'modTap': {
      const side = action.mods.right ? 'R' : 'L'
      const names: Record<Mod, string> = { ctrl: 'CTRL', shift: 'SHIFT', alt: 'ALT', gui: 'GUI' }
      let qmk = action.code
      for (const m of [...action.mods.mods].reverse()) qmk = `${side}${names[m]}(${qmk})`
      return qmk
    }
    case 'oneShotMod': {
      const side = action.mods.right ? 'R' : 'L'
      const names: Record<Mod, string> = { ctrl: 'CTRL', shift: 'SHIFT', alt: 'ALT', gui: 'GUI' }
      const mods = action.mods.mods.map((m) => `${side}${names[m]}`)
      return `OSM(${mods.join('|')})`
    }
    case 'layer':
      return `${action.op}(${action.layer})`
    case 'layerTap':
      return `LT(${action.layer},${action.code})`
    case 'layerMod':
      return `LM(${action.layer})`
    case 'macro':
      return `M${action.index}`
    case 'tapDance':
      return `TD(${action.index})`
    case 'raw':
      return `0x${action.value.toString(16).toUpperCase().padStart(4, '0')}`
  }
}

const DEMO_KEYS: [number, number][] = [
  [0, 0],
  [0, 1],
  [0, 2],
  [1, 0],
  [0, 1],
  [0, 0],
]

let demoStarted = false

function startDemoTimers(): void {
  if (demoStarted || isNodeTestEnv || MOCK_STATE) return
  demoStarted = true
  let keyIndex = 0
  setInterval(() => {
    const [r, c] = DEMO_KEYS[keyIndex % DEMO_KEYS.length]
    keyIndex++
    emit('device://keys', { keys: [[r, c]] })
  }, 2500)
  setInterval(() => {
    layerState = {
      ...layerState,
      active: layerState.active === 0 ? 1 : 0,
      layerMask: layerState.active === 0 ? 0b11 : 0b01,
    }
    emit('device://layer', layerState)
  }, 8000)
  if (SWITCH_MODE) {
    setTimeout(() => {
      snapshot = minipegSnapshot()
      profile = minipegProfile()
      status = { ...status, deviceName: snapshot.name }
      emit('device://snapshot', snapshot)
      emit('profile://changed', profile)
      emit('device://status', status)
    }, 6000)
  }
}

function applyChanges(changes: Change[], backup: boolean): ApplyReport {
  const total = changes.length
  const describe = (change: Change): string => {
    if (change.type === 'key') return `L${change.layer} ${change.row},${change.col}`
    if (change.type === 'macro') return `Macro ${change.index}`
    return `Tap-dance ${change.index}`
  }
  changes.forEach((change, i) => {
    emit('apply://progress', { done: i, total, label: describe(change) })
    if (change.type === 'key') {
      const row = snapshot.keymap[change.layer]?.[change.row]
      if (row) row[change.col] = { raw: 0, qmk: qmkOf(change.action), action: change.action }
    } else if (change.type === 'macro') {
      snapshot.macros[change.index] = change.steps
    } else {
      const td = snapshot.tapDances[change.index]
      if (td) {
        const toEntry = (action: Action): KeyEntry => ({ raw: 0, qmk: qmkOf(action), action })
        td.onTap = toEntry(change.value.onTap)
        td.onHold = toEntry(change.value.onHold)
        td.onDoubleTap = toEntry(change.value.onDoubleTap)
        td.onTapHold = toEntry(change.value.onTapHold)
        td.tappingTerm = change.value.tappingTerm
      }
    }
    emit('apply://progress', { done: i + 1, total, label: describe(change) })
  })
  emit('device://snapshot', snapshot)
  const stamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19)
  return {
    applied: changes.length,
    verified: true,
    backupPath: backup ? `~/.local/share/padlet/backups/kowgary16-${stamp}.vil` : null,
    errors: [],
  }
}

let unlockTimer: ReturnType<typeof setInterval> | null = null

function runUnlockSequence(): void {
  if (status.unlocked || unlockTimer) return
  let counter = 50
  emit('device://unlock', { unlocked: false, inProgress: true, counter, keys: [[0, 0], [0, 1]] })
  unlockTimer = setInterval(() => {
    counter -= 1
    if (counter <= 0) {
      if (unlockTimer) clearInterval(unlockTimer)
      unlockTimer = null
      status = { ...status, unlocked: true }
      emit('device://unlock', { unlocked: true, inProgress: false, counter: 0, keys: [] })
      emit('device://status', status)
      return
    }
    emit('device://unlock', { unlocked: false, inProgress: true, counter, keys: [[0, 0], [0, 1]] })
  }, 200)
}

function cancelUnlockSequence(): void {
  if (unlockTimer) clearInterval(unlockTimer)
  unlockTimer = null
  emit('device://unlock', { unlocked: false, inProgress: false, counter: 0, keys: [] })
}

function macroSummary(steps: MacroStep[]): string {
  const downs = steps.filter((s) => s.type === 'down').map((s) => (s as { code: string }).code)
  const ups = steps.filter((s) => s.type === 'up').map((s) => (s as { code: string }).code)
  const isChord =
    downs.length > 0 && ups.length === downs.length && JSON.stringify([...downs].reverse()) === JSON.stringify(ups)
  if (isChord) return downs.join('+')
  const text = steps.find((s) => s.type === 'text')
  if (text) return (text as { text: string }).text.slice(0, 12)
  const tap = steps.find((s) => s.type === 'tap')
  if (tap) return (tap as { code: string }).code
  return ''
}

const CATALOG: KeycodeInfo[] = buildCatalog()

function info(qmk: string, raw: number, group: KeycodeInfo['group'], aliases: string[]): KeycodeInfo {
  return { qmk, raw, group, aliases }
}

function buildCatalog(): KeycodeInfo[] {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('')
  const out: KeycodeInfo[] = letters.map((l, i) => info(`KC_${l}`, 0x04 + i, 'letter', [l]))
  const digits = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0']
  digits.forEach((d, i) => out.push(info(`KC_${d}`, 0x1e + i, 'number', [d])))
  for (let i = 1; i <= 24; i++) {
    out.push(info(`KC_F${i}`, i <= 12 ? 0x3a + i - 1 : 0x68 + i - 13, 'function', [`F${i}`]))
  }
  out.push(
    info('KC_ESCAPE', 0x29, 'navigation', ['KC_ESC', 'Escape']),
    info('KC_TAB', 0x2b, 'navigation', ['Tab']),
    info('KC_PSCREEN', 0x46, 'navigation', ['KC_PSCR', 'Print screen']),
    info('KC_SCROLLLOCK', 0x47, 'navigation', ['KC_SCRL', 'Scroll lock']),
    info('KC_PAUSE', 0x48, 'navigation', ['KC_PAUS', 'Pause']),
    info('KC_INSERT', 0x49, 'navigation', ['KC_INS', 'Insert']),
    info('KC_HOME', 0x4a, 'navigation', ['Home']),
    info('KC_PGUP', 0x4b, 'navigation', ['Page up']),
    info('KC_DELETE', 0x4c, 'navigation', ['KC_DEL', 'Delete', '⌦']),
    info('KC_END', 0x4d, 'navigation', ['End']),
    info('KC_PGDOWN', 0x4e, 'navigation', ['KC_PGDN', 'Page down']),
    info('KC_RIGHT', 0x4f, 'navigation', ['KC_RGHT', 'Right', '→']),
    info('KC_LEFT', 0x50, 'navigation', ['Left', '←']),
    info('KC_DOWN', 0x51, 'navigation', ['Down', '↓']),
    info('KC_UP', 0x52, 'navigation', ['Up', '↑']),
    info('KC_CAPSLOCK', 0x39, 'navigation', ['KC_CAPS', 'Caps lock']),
    info('KC_ENTER', 0x28, 'editing', ['KC_ENT', 'Return', '↩']),
    info('KC_BSPACE', 0x2a, 'editing', ['KC_BSPC', '⌫', 'Backspace']),
    info('KC_SPACE', 0x2c, 'editing', ['KC_SPC', 'Space']),
    info('KC_GRAVE', 0x35, 'symbol', ['KC_GRV', '`']),
    info('KC_MINUS', 0x2d, 'symbol', ['KC_MINS', '-']),
    info('KC_EQUAL', 0x2e, 'symbol', ['KC_EQL', '=']),
    info('KC_LBRACKET', 0x2f, 'symbol', ['KC_LBRC', '[']),
    info('KC_RBRACKET', 0x30, 'symbol', ['KC_RBRC', ']']),
    info('KC_BSLASH', 0x31, 'symbol', ['KC_BSLS', '\\']),
    info('KC_SCOLON', 0x33, 'symbol', ['KC_SCLN', ';']),
    info('KC_QUOTE', 0x34, 'symbol', ['KC_QUOT', "'"]),
    info('KC_COMMA', 0x36, 'symbol', [',']),
    info('KC_DOT', 0x37, 'symbol', ['.', 'Period']),
    info('KC_SLASH', 0x38, 'symbol', ['KC_SLSH', '/']),
    info('KC_KP_SLASH', 0x54, 'numpad', ['Numpad /']),
    info('KC_KP_ASTERISK', 0x55, 'numpad', ['Numpad *']),
    info('KC_KP_MINUS', 0x56, 'numpad', ['Numpad −']),
    info('KC_KP_PLUS', 0x57, 'numpad', ['Numpad +']),
    info('KC_KP_ENTER', 0x58, 'numpad', ['Numpad ↩']),
    info('KC_KP_1', 0x59, 'numpad', ['KC_P1', 'Numpad 1']),
    info('KC_KP_2', 0x5a, 'numpad', ['KC_P2', 'Numpad 2']),
    info('KC_KP_3', 0x5b, 'numpad', ['KC_P3', 'Numpad 3']),
    info('KC_KP_4', 0x5c, 'numpad', ['KC_P4', 'Numpad 4']),
    info('KC_KP_5', 0x5d, 'numpad', ['KC_P5', 'Numpad 5']),
    info('KC_KP_6', 0x5e, 'numpad', ['KC_P6', 'Numpad 6']),
    info('KC_KP_7', 0x5f, 'numpad', ['KC_P7', 'Numpad 7']),
    info('KC_KP_8', 0x60, 'numpad', ['KC_P8', 'Numpad 8']),
    info('KC_KP_9', 0x61, 'numpad', ['KC_P9', 'Numpad 9']),
    info('KC_KP_0', 0x62, 'numpad', ['KC_P0', 'Numpad 0']),
    info('KC_KP_DOT', 0x63, 'numpad', ['Numpad .']),
    info('KC_NONUS_HASH', 0x32, 'international', ['KC_NUHS', 'Non-US #']),
    info('KC_NONUS_BACKSLASH', 0x64, 'international', ['KC_NONUS_BSLASH', 'KC_NUBS', 'Non-US \\']),
    info('KC_PWR', 0x65, 'system', ['Power']),
    info('KC_SLEP', 0x66, 'system', ['Sleep']),
    info('KC_WAKE', 0x67, 'system', ['Wake']),
    info('KC_NO', 0x0000, 'special', ['None']),
    info('KC_TRANSPARENT', 0x0001, 'special', ['KC_TRNS', 'Transparent']),
    info('KC_LCTRL', 0xe0, 'modifier', ['KC_LCTL', 'Ctrl', '⌃']),
    info('KC_LSHIFT', 0xe1, 'modifier', ['KC_LSFT', 'Shift', '⇧']),
    info('KC_LALT', 0xe2, 'modifier', ['KC_LOPT', 'Alt', '⌥']),
    info('KC_LGUI', 0xe3, 'modifier', ['KC_LCMD', 'KC_LWIN', 'Cmd', 'Super', '⌘']),
    info('KC_RCTRL', 0xe4, 'modifier', ['KC_RCTL', 'RCtrl']),
    info('KC_RSHIFT', 0xe5, 'modifier', ['KC_RSFT', 'RShift']),
    info('KC_RALT', 0xe6, 'modifier', ['KC_ALGR', 'RAlt']),
    info('KC_RGUI', 0xe7, 'modifier', ['KC_RCMD', 'KC_RWIN', 'RCmd', 'RSuper']),
    info('KC_MPLY', 0xe8, 'media', ['Play', 'Pause']),
    info('KC_MNXT', 0xe9, 'media', ['Next track']),
    info('KC_MPRV', 0xea, 'media', ['Previous track']),
    info('KC_MSTP', 0xeb, 'media', ['Stop']),
    info('KC_VOLU', 0xec, 'media', ['Volume up']),
    info('KC_VOLD', 0xed, 'media', ['Volume down']),
    info('KC_MUTE', 0xee, 'media', ['KC_AUDIO_MUTE', 'Mute']),
    info('KC_BRIU', 0x6b, 'media', ['Brightness up', 'Bright up']),
    info('KC_BRID', 0x6c, 'media', ['Brightness down', 'Bright down']),
    info('KC_MS_U', 0xf0, 'mouse', ['KC_MS_UP', 'Mouse up', 'Mouse ↑']),
    info('KC_MS_D', 0xf1, 'mouse', ['KC_MS_DOWN', 'Mouse down', 'Mouse ↓']),
    info('KC_MS_L', 0xf2, 'mouse', ['KC_MS_LEFT', 'Mouse left', 'Mouse ←']),
    info('KC_MS_R', 0xf3, 'mouse', ['KC_MS_RIGHT', 'Mouse right', 'Mouse →']),
    info('KC_BTN1', 0xf4, 'mouse', ['Click']),
    info('KC_BTN2', 0xf5, 'mouse', ['Right click']),
    info('KC_BTN3', 0xf6, 'mouse', ['Middle click']),
    info('KC_WH_U', 0xf7, 'mouse', ['KC_MS_WH_UP', 'Wheel up', 'Scroll ↑']),
    info('KC_WH_D', 0xf8, 'mouse', ['KC_MS_WH_DOWN', 'Wheel down', 'Scroll ↓']),
    info('KC_WH_L', 0xf9, 'mouse', ['KC_MS_WH_LEFT', 'Wheel left']),
    info('KC_WH_R', 0xfa, 'mouse', ['KC_MS_WH_RIGHT', 'Wheel right']),
  )
  return out
}

export const mock = {
  getStatus(): DeviceStatus {
    startDemoTimers()
    return status
  },
  getSnapshot(): Snapshot | null {
    startDemoTimers()
    return MOCK_STATE || disconnected ? null : snapshot
  },
  refreshSnapshot(): Snapshot {
    startDemoTimers()
    if (!MOCK_STATE) emit('device://snapshot', snapshot)
    return snapshot
  },
  getLayerState(): LayerState {
    startDemoTimers()
    return layerState
  },
  resetLayerState(): LayerState {
    layerState = { active: 0, layerMask: 1, defaultLayer: 0, source: 'simulated' }
    emit('device://layer', layerState)
    return layerState
  },
  unlockStart(): void {
    startDemoTimers()
    runUnlockSequence()
  },
  unlockCancel(): void {
    cancelUnlockSequence()
  },
  encodeAction(action: Action): KeyEntry {
    return { raw: 0, qmk: qmkOf(action), action }
  },
  keycodeCatalog(): KeycodeInfo[] {
    return CATALOG
  },
  applyChanges,
  exportVil(path: string): void {
    void path
  },
  importVil(): ApplyReport {
    return { applied: 0, verified: true, backupPath: null, errors: [] }
  },
  getProfile(): Profile {
    return profile
  },
  saveProfile(next: Profile): Profile {
    profile = next
    emit('profile://changed', profile)
    return profile
  },
  backupsDir(): string {
    return '~/.local/share/padlet/backups'
  },
  setHudVisible(_visible: boolean): void {
    void _visible
  },
  rebootBootloader(): { backupPath: string } {
    const stamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19)
    const backupPath = `~/.local/share/padlet/backups/${snapshot.name.toLowerCase()}-${stamp}.vil`
    disconnected = true
    status = {
      state: 'searching',
      deviceName: snapshot.name,
      hidPath: null,
      unlocked: false,
      padletFirmware: status.padletFirmware,
      message: null,
    }
    emit('device://status', status)
    return { backupPath }
  },
  getSettings(): Settings {
    return settings
  },
  saveSettings(next: Settings): Settings {
    settings = next
    emit('settings://changed', settings)
    return settings
  },
  onSettingsChanged(handler: (payload: Settings) => void): () => void {
    return subscribeTyped('settings://changed', handler)
  },
  onStatus(handler: (payload: DeviceStatus) => void): () => void {
    return subscribeTyped('device://status', handler)
  },
  onSnapshot(handler: (payload: Snapshot) => void): () => void {
    return subscribeTyped('device://snapshot', handler)
  },
  onKeys(handler: (payload: { keys: [number, number][] }) => void): () => void {
    return subscribeTyped('device://keys', handler)
  },
  onLayer(handler: (payload: LayerState) => void): () => void {
    return subscribeTyped('device://layer', handler)
  },
  onUnlock(handler: (payload: { unlocked: boolean; inProgress: boolean; counter: number; keys: [number, number][] }) => void): () => void {
    return subscribeTyped('device://unlock', handler)
  },
  onApplyProgress(handler: (payload: { done: number; total: number; label: string }) => void): () => void {
    return subscribeTyped('apply://progress', handler)
  },
  onProfileChanged(handler: (payload: Profile) => void): () => void {
    return subscribeTyped('profile://changed', handler)
  },
  listOpenWindows(): OpenWindows {
    return {
      backend: 'hyprland',
      windows: [
        { appClass: 'blender', title: 'Blender — untitled.blend' },
        { appClass: 'Godot_Engine', title: 'Godot Engine — project' },
        { appClass: 'kitty', title: 'kitty' },
      ],
    }
  },
  macroSummary,
}
