export type Mod = 'ctrl' | 'shift' | 'alt' | 'gui';

export interface ModSet { mods: Mod[]; right: boolean }

export type LayerOp = 'MO' | 'TG' | 'TO' | 'DF' | 'OSL' | 'TT';

export type Action =
  | { kind: 'none' }
  | { kind: 'transparent' }
  | { kind: 'key'; code: string }
  | { kind: 'shortcut'; mods: ModSet; code: string }
  | { kind: 'modTap'; mods: ModSet; code: string }
  | { kind: 'oneShotMod'; mods: ModSet }
  | { kind: 'layer'; op: LayerOp; layer: number }
  | { kind: 'layerTap'; layer: number; code: string }
  | { kind: 'layerMod'; layer: number; mods: ModSet }
  | { kind: 'macro'; index: number }
  | { kind: 'tapDance'; index: number }
  | { kind: 'raw'; value: number };

export interface KeyEntry { raw: number; qmk: string; action: Action }

export type MacroStep =
  | { type: 'text'; text: string }
  | { type: 'tap' | 'down' | 'up'; code: string }
  | { type: 'delay'; ms: number };

export interface TapDance {
  onTap: KeyEntry;
  onHold: KeyEntry;
  onDoubleTap: KeyEntry;
  onTapHold: KeyEntry;
  tappingTerm: number;
}

export interface TapDanceEdit {
  onTap: Action;
  onHold: Action;
  onDoubleTap: Action;
  onTapHold: Action;
  tappingTerm: number;
}

export interface Combo { keys: KeyEntry[]; output: KeyEntry }

export interface EncoderEntry { ccw: KeyEntry; cw: KeyEntry }

export interface Snapshot {
  uid: string;
  name: string;
  viaProtocol: number;
  vialProtocol: number;
  rows: number;
  cols: number;
  layerCount: number;
  keymap: KeyEntry[][][];
  encoders: EncoderEntry[][];
  macroCount: number;
  macroBufferSize: number;
  macros: MacroStep[][];
  tapDances: TapDance[];
  combos: Combo[];
}

export type KeyGroup =
  | 'letter' | 'number' | 'function' | 'navigation' | 'editing' | 'symbol'
  | 'modifier' | 'numpad' | 'media' | 'system' | 'mouse' | 'international' | 'special' | 'other';

export interface KeycodeInfo { qmk: string; raw: number; group: KeyGroup; aliases: string[] }

export type ConnectionState = 'searching' | 'permissionDenied' | 'connected' | 'error';

export interface DeviceStatus {
  state: ConnectionState;
  deviceName: string | null;
  hidPath: string | null;
  unlocked: boolean;
  padletFirmware: boolean;
  message: string | null;
}

export interface UnlockProgress { unlocked: boolean; inProgress: boolean; counter: number; keys: [number, number][] }

export interface LayerState { active: number; layerMask: number; defaultLayer: number; source: 'simulated' | 'firmware' }

export interface PressedKeys { keys: [number, number][] }

export type Change =
  | { type: 'key'; layer: number; row: number; col: number; action: Action }
  | { type: 'macro'; index: number; steps: MacroStep[] }
  | { type: 'tapDance'; index: number; value: TapDanceEdit };

export interface ApplyProgress { done: number; total: number; label: string }

export interface ApplyReport { applied: number; verified: boolean; backupPath: string | null; errors: string[] }

export interface LayerMeta { name: string; color: string }

export interface KeyMeta { label: string | null; icon: string | null; raw: number }

export interface Profile {
  version: 1;
  deviceUid: string | null;
  layers: LayerMeta[];
  keys: Record<string, KeyMeta>;
  macroNames: Record<string, string>;
}

export type HudShowMode = 'always' | 'appFocused' | 'appVisible'

export interface Settings {
  keyTextScale: number
  hudTextScale: number
  hudKeySize: number
  keyPressAnimation: boolean
  keySounds: boolean
  keySoundVolume: number
  hudShowMode: HudShowMode
  hudApps: string[]
}

export interface OpenWindow { appClass: string; title: string }

export interface OpenWindows { backend: 'hyprland' | 'x11' | 'unsupported'; windows: OpenWindow[] }
