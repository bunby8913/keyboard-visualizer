import type {
  Action,
  ApplyReport,
  ApplyProgress,
  Change,
  DeviceStatus,
  KeyEntry,
  KeycodeInfo,
  LayerState,
  Profile,
  Settings,
  Snapshot,
  UnlockProgress,
  PressedKeys,
  OpenWindows,
} from './types'
import { mock } from './mock'

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

async function invokeCmd<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<T>(cmd, args)
}

export function getStatus(): Promise<DeviceStatus> {
  if (!isTauri()) return Promise.resolve(mock.getStatus())
  return invokeCmd<DeviceStatus>('get_status')
}

export function getSnapshot(): Promise<Snapshot | null> {
  if (!isTauri()) return Promise.resolve(mock.getSnapshot())
  return invokeCmd<Snapshot | null>('get_snapshot')
}

export function refreshSnapshot(): Promise<Snapshot> {
  if (!isTauri()) return Promise.resolve(mock.refreshSnapshot())
  return invokeCmd<Snapshot>('refresh_snapshot')
}

export function getLayerState(): Promise<LayerState> {
  if (!isTauri()) return Promise.resolve(mock.getLayerState())
  return invokeCmd<LayerState>('get_layer_state')
}

export function resetLayerState(): Promise<LayerState> {
  if (!isTauri()) return Promise.resolve(mock.resetLayerState())
  return invokeCmd<LayerState>('reset_layer_state')
}

export function unlockStart(): Promise<void> {
  if (!isTauri()) {
    mock.unlockStart()
    return Promise.resolve()
  }
  return invokeCmd<void>('unlock_start')
}

export function unlockCancel(): Promise<void> {
  if (!isTauri()) {
    mock.unlockCancel()
    return Promise.resolve()
  }
  return invokeCmd<void>('unlock_cancel')
}

export function encodeAction(action: Action): Promise<KeyEntry> {
  if (!isTauri()) return Promise.resolve(mock.encodeAction(action))
  return invokeCmd<KeyEntry>('encode_action', { action })
}

export function keycodeCatalog(): Promise<KeycodeInfo[]> {
  if (!isTauri()) return Promise.resolve(mock.keycodeCatalog())
  return invokeCmd<KeycodeInfo[]>('keycode_catalog')
}

export function applyChanges(changes: Change[], backup: boolean, deviceUid: string | null): Promise<ApplyReport> {
  if (!isTauri()) return Promise.resolve(mock.applyChanges(changes, backup))
  return invokeCmd<ApplyReport>('apply_changes', { changes, backup, deviceUid })
}

export function exportVil(path: string): Promise<void> {
  if (!isTauri()) {
    mock.exportVil(path)
    return Promise.resolve()
  }
  return invokeCmd<void>('export_vil', { path })
}

export function importVil(path: string): Promise<ApplyReport> {
  if (!isTauri()) return Promise.resolve(mock.importVil())
  return invokeCmd<ApplyReport>('import_vil', { path })
}

export function getProfile(): Promise<Profile> {
  if (!isTauri()) return Promise.resolve(mock.getProfile())
  return invokeCmd<Profile>('get_profile')
}

export function saveProfile(profile: Profile): Promise<Profile> {
  if (!isTauri()) return Promise.resolve(mock.saveProfile(profile))
  return invokeCmd<Profile>('save_profile', { profile })
}

export function backupsDir(): Promise<string> {
  if (!isTauri()) return Promise.resolve(mock.backupsDir())
  return invokeCmd<string>('backups_dir')
}

export function setHudVisible(visible: boolean): Promise<void> {
  if (!isTauri()) {
    mock.setHudVisible(visible)
    return Promise.resolve()
  }
  return invokeCmd<void>('set_hud_visible', { visible })
}

export function rebootBootloader(): Promise<{ backupPath: string }> {
  if (!isTauri()) return Promise.resolve(mock.rebootBootloader())
  return invokeCmd<{ backupPath: string }>('reboot_bootloader')
}

export function getSettings(): Promise<Settings> {
  if (!isTauri()) return Promise.resolve(mock.getSettings())
  return invokeCmd<Settings>('get_settings')
}

export function saveSettings(settings: Settings): Promise<Settings> {
  if (!isTauri()) return Promise.resolve(mock.saveSettings(settings))
  return invokeCmd<Settings>('save_settings', { settings })
}

export function listOpenWindows(): Promise<OpenWindows> {
  if (!isTauri()) return Promise.resolve(mock.listOpenWindows())
  return invokeCmd<OpenWindows>('list_open_windows')
}

type EventPayloadMap = {
  'device://status': DeviceStatus
  'device://snapshot': Snapshot
  'device://keys': PressedKeys
  'device://layer': LayerState
  'device://unlock': UnlockProgress
  'apply://progress': ApplyProgress
  'profile://changed': Profile
  'settings://changed': Settings
}

export type EventName = keyof EventPayloadMap

export function onEvent<K extends EventName>(
  event: K,
  handler: (payload: EventPayloadMap[K]) => void,
): Promise<() => void> {
  if (!isTauri()) {
    const subs: { [K in EventName]: (h: (p: EventPayloadMap[K]) => void) => () => void } = {
      'device://status': mock.onStatus,
      'device://snapshot': mock.onSnapshot,
      'device://keys': mock.onKeys,
      'device://layer': mock.onLayer,
      'device://unlock': mock.onUnlock,
      'apply://progress': mock.onApplyProgress,
      'profile://changed': mock.onProfileChanged,
      'settings://changed': mock.onSettingsChanged,
    }
    const subscribe = subs[event] as unknown as (h: (p: EventPayloadMap[K]) => void) => () => void
    return Promise.resolve(subscribe(handler))
  }
  return import('@tauri-apps/api/event').then(({ listen }) =>
    listen<EventPayloadMap[K]>(event, (e) => handler(e.payload)),
  )
}
