use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mod {
    Ctrl,
    Shift,
    Alt,
    Gui,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModSet {
    pub mods: Vec<Mod>,
    pub right: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerOp {
    #[serde(rename = "MO")]
    Mo,
    #[serde(rename = "TG")]
    Tg,
    #[serde(rename = "TO")]
    To,
    #[serde(rename = "DF")]
    Df,
    #[serde(rename = "OSL")]
    Osl,
    #[serde(rename = "TT")]
    Tt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    None,
    Transparent,
    Key { code: String },
    Shortcut { mods: ModSet, code: String },
    ModTap { mods: ModSet, code: String },
    OneShotMod { mods: ModSet },
    Layer { op: LayerOp, layer: u8 },
    LayerTap { layer: u8, code: String },
    LayerMod { layer: u8, mods: ModSet },
    Macro { index: u8 },
    TapDance { index: u8 },
    Raw { value: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyEntry {
    pub raw: u16,
    pub qmk: String,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum MacroStep {
    Text { text: String },
    Tap { code: String },
    Down { code: String },
    Up { code: String },
    Delay { ms: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TapDance {
    pub on_tap: KeyEntry,
    pub on_hold: KeyEntry,
    pub on_double_tap: KeyEntry,
    pub on_tap_hold: KeyEntry,
    pub tapping_term: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TapDanceEdit {
    pub on_tap: Action,
    pub on_hold: Action,
    pub on_double_tap: Action,
    pub on_tap_hold: Action,
    pub tapping_term: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Combo {
    pub keys: Vec<KeyEntry>,
    pub output: KeyEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncoderEntry {
    pub ccw: KeyEntry,
    pub cw: KeyEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub uid: String,
    pub name: String,
    pub via_protocol: u16,
    pub vial_protocol: u32,
    pub rows: u8,
    pub cols: u8,
    pub layer_count: u8,
    pub keymap: Vec<Vec<Vec<KeyEntry>>>,
    pub encoders: Vec<Vec<EncoderEntry>>,
    pub macro_count: u8,
    pub macro_buffer_size: u16,
    pub macros: Vec<Vec<MacroStep>>,
    pub tap_dances: Vec<TapDance>,
    pub combos: Vec<Combo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyGroup {
    Letter,
    Number,
    Function,
    Navigation,
    Editing,
    Symbol,
    Modifier,
    Numpad,
    Media,
    System,
    Mouse,
    International,
    Special,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeycodeInfo {
    pub qmk: String,
    pub raw: u16,
    pub group: KeyGroup,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Change {
    Key {
        layer: u8,
        row: u8,
        col: u8,
        action: Action,
    },
    Macro {
        index: u8,
        steps: Vec<MacroStep>,
    },
    TapDance {
        index: u8,
        value: TapDanceEdit,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionState {
    #[serde(rename = "searching")]
    Searching,
    #[serde(rename = "permissionDenied")]
    PermissionDenied,
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "error")]
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatus {
    pub state: ConnectionState,
    pub device_name: Option<String>,
    pub hid_path: Option<String>,
    pub unlocked: bool,
    pub padlet_firmware: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockProgress {
    pub unlocked: bool,
    pub in_progress: bool,
    pub counter: u8,
    pub keys: Vec<(u8, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerSource {
    #[serde(rename = "simulated")]
    Simulated,
    #[serde(rename = "firmware")]
    Firmware,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerState {
    pub active: u8,
    pub layer_mask: u32,
    pub default_layer: u8,
    pub source: LayerSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PressedKeys {
    pub keys: Vec<(u8, u8)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyProgress {
    pub done: u32,
    pub total: u32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    pub applied: u32,
    pub verified: bool,
    pub backup_path: Option<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebootReport {
    pub backup_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HudShowMode {
    #[default]
    Always,
    AppFocused,
    AppVisible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub key_text_scale: f32,
    pub hud_text_scale: f32,
    pub hud_key_size: u16,
    pub key_press_animation: bool,
    pub key_sounds: bool,
    pub key_sound_volume: u16,
    pub hud_show_mode: HudShowMode,
    pub hud_apps: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            key_text_scale: 1.0,
            hud_text_scale: 1.0,
            hud_key_size: 54,
            key_press_animation: true,
            key_sounds: false,
            key_sound_volume: 35,
            hud_show_mode: HudShowMode::Always,
            hud_apps: Vec::new(),
        }
    }
}

fn clamp_scale(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.8, 2.0)
    } else {
        1.0
    }
}

fn normalize_hud_apps(apps: Vec<String>) -> Vec<String> {
    let mut normalized = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for app in apps {
        let trimmed = app.trim();
        if trimmed.is_empty() {
            continue;
        }
        let app: String = trimmed.chars().take(64).collect();
        let key = app.to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        normalized.push(app);
        if normalized.len() >= 32 {
            break;
        }
    }
    normalized
}

impl Settings {
    pub fn clamped(self) -> Self {
        Self {
            key_text_scale: clamp_scale(self.key_text_scale),
            hud_text_scale: clamp_scale(self.hud_text_scale),
            hud_key_size: self.hud_key_size.clamp(40, 96),
            key_press_animation: self.key_press_animation,
            key_sounds: self.key_sounds,
            key_sound_volume: self.key_sound_volume.clamp(0, 100),
            hud_show_mode: self.hud_show_mode,
            hud_apps: normalize_hud_apps(self.hud_apps),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWindows {
    pub backend: String,
    pub windows: Vec<OpenWindow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWindow {
    pub app_class: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerMeta {
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyMeta {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    pub raw: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub version: u8,
    pub device_uid: Option<String>,
    pub layers: Vec<LayerMeta>,
    pub keys: BTreeMap<String, KeyMeta>,
    pub macro_names: BTreeMap<String, String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            version: 1,
            device_uid: None,
            layers: default_layers(),
            keys: BTreeMap::new(),
            macro_names: BTreeMap::new(),
        }
    }
}

const LAYER_COLORS: [&str; 10] = [
    "#7c8cff", "#2dd4bf", "#f5b84a", "#f472b6", "#60a5fa", "#a3e635", "#fb923c", "#c084fc",
    "#22d3ee", "#f87171",
];

pub fn layer_meta(index: usize) -> LayerMeta {
    LayerMeta {
        name: if index == 0 {
            "Base".to_string()
        } else {
            format!("Layer {index}")
        },
        color: LAYER_COLORS[index % LAYER_COLORS.len()].to_string(),
    }
}

pub fn default_layers() -> Vec<LayerMeta> {
    (0..10).map(layer_meta).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mods(list: &[Mod], right: bool) -> ModSet {
        ModSet {
            mods: list.to_vec(),
            right,
        }
    }

    #[test]
    fn action_json_contract() {
        let cases = [
            (Action::None, json!({"kind": "none"})),
            (Action::Transparent, json!({"kind": "transparent"})),
            (
                Action::Key {
                    code: "KC_A".to_string(),
                },
                json!({"kind": "key", "code": "KC_A"}),
            ),
            (
                Action::Shortcut {
                    mods: mods(&[Mod::Ctrl, Mod::Gui], true),
                    code: "KC_C".to_string(),
                },
                json!({"kind": "shortcut", "mods": {"mods": ["ctrl", "gui"], "right": true}, "code": "KC_C"}),
            ),
            (
                Action::ModTap {
                    mods: mods(&[Mod::Shift], false),
                    code: "KC_B".to_string(),
                },
                json!({"kind": "modTap", "mods": {"mods": ["shift"], "right": false}, "code": "KC_B"}),
            ),
            (
                Action::OneShotMod {
                    mods: mods(&[Mod::Alt], true),
                },
                json!({"kind": "oneShotMod", "mods": {"mods": ["alt"], "right": true}}),
            ),
            (
                Action::Layer {
                    op: LayerOp::To,
                    layer: 3,
                },
                json!({"kind": "layer", "op": "TO", "layer": 3}),
            ),
            (
                Action::Layer {
                    op: LayerOp::Osl,
                    layer: 4,
                },
                json!({"kind": "layer", "op": "OSL", "layer": 4}),
            ),
            (
                Action::LayerTap {
                    layer: 1,
                    code: "KC_B".to_string(),
                },
                json!({"kind": "layerTap", "layer": 1, "code": "KC_B"}),
            ),
            (
                Action::LayerMod {
                    layer: 2,
                    mods: mods(&[Mod::Gui], false),
                },
                json!({"kind": "layerMod", "layer": 2, "mods": {"mods": ["gui"], "right": false}}),
            ),
            (
                Action::Macro { index: 7 },
                json!({"kind": "macro", "index": 7}),
            ),
            (
                Action::TapDance { index: 2 },
                json!({"kind": "tapDance", "index": 2}),
            ),
            (
                Action::Raw { value: 0x7C00 },
                json!({"kind": "raw", "value": 31744}),
            ),
        ];
        for (action, value) in cases {
            assert_eq!(serde_json::to_value(&action).unwrap(), value);
            assert_eq!(serde_json::from_value::<Action>(value).unwrap(), action);
        }
    }

    #[test]
    fn macro_and_change_json_contract() {
        assert_eq!(
            serde_json::to_value(MacroStep::Text {
                text: "hi".to_string()
            })
            .unwrap(),
            json!({"type": "text", "text": "hi"})
        );
        assert_eq!(
            serde_json::to_value(MacroStep::Delay { ms: 42 }).unwrap(),
            json!({"type": "delay", "ms": 42})
        );
        assert_eq!(
            serde_json::to_value(Change::Key {
                layer: 0,
                row: 3,
                col: 1,
                action: Action::Key {
                    code: "KC_A".to_string()
                },
            })
            .unwrap(),
            json!({"type": "key", "layer": 0, "row": 3, "col": 1, "action": {"kind": "key", "code": "KC_A"}})
        );
        assert_eq!(
            serde_json::to_value(Change::Macro {
                index: 1,
                steps: vec![MacroStep::Tap {
                    code: "KC_A".to_string()
                }],
            })
            .unwrap(),
            json!({"type": "macro", "index": 1, "steps": [{"type": "tap", "code": "KC_A"}]})
        );
        let value = json!({
            "type": "tapDance",
            "index": 2,
            "value": {
                "onTap": {"kind": "none"},
                "onHold": {"kind": "transparent"},
                "onDoubleTap": {"kind": "key", "code": "KC_B"},
                "onTapHold": {"kind": "macro", "index": 0},
                "tappingTerm": 175
            }
        });
        assert!(serde_json::from_value::<Change>(value).is_ok());
    }

    #[test]
    fn groups_and_keycode_info_json_contract() {
        assert_eq!(
            serde_json::to_value(KeyGroup::Mouse).unwrap(),
            json!("mouse")
        );
        assert_eq!(
            serde_json::to_value(KeyGroup::International).unwrap(),
            json!("international")
        );
        assert_eq!(
            serde_json::to_value(KeycodeInfo {
                qmk: "KC_A".to_string(),
                raw: 4,
                group: KeyGroup::Letter,
                aliases: vec!["A".to_string()],
            })
            .unwrap(),
            json!({"qmk": "KC_A", "raw": 4, "group": "letter", "aliases": ["A"]})
        );
    }

    #[test]
    fn runtime_types_json_contract() {
        assert_eq!(
            serde_json::to_value(ConnectionState::PermissionDenied).unwrap(),
            json!("permissionDenied")
        );
        assert_eq!(
            serde_json::to_value(DeviceStatus {
                state: ConnectionState::Connected,
                device_name: Some("kowgary16".to_string()),
                hid_path: Some("/dev/hidraw3".to_string()),
                unlocked: true,
                padlet_firmware: true,
                message: None,
            })
            .unwrap(),
            json!({
                "state": "connected",
                "deviceName": "kowgary16",
                "hidPath": "/dev/hidraw3",
                "unlocked": true,
                "padletFirmware": true,
                "message": null
            })
        );
        assert_eq!(
            serde_json::to_value(UnlockProgress {
                unlocked: false,
                in_progress: true,
                counter: 3,
                keys: vec![(0, 1), (2, 3)],
            })
            .unwrap(),
            json!({
                "unlocked": false,
                "inProgress": true,
                "counter": 3,
                "keys": [[0, 1], [2, 3]]
            })
        );
        assert_eq!(
            serde_json::to_value(LayerState {
                active: 2,
                layer_mask: 4,
                default_layer: 1,
                source: LayerSource::Simulated,
            })
            .unwrap(),
            json!({"active": 2, "layerMask": 4, "defaultLayer": 1, "source": "simulated"})
        );
        assert_eq!(
            serde_json::to_value(PressedKeys { keys: vec![(3, 3)] }).unwrap(),
            json!({"keys": [[3, 3]]})
        );
        assert_eq!(
            serde_json::to_value(ApplyProgress {
                done: 1,
                total: 4,
                label: "L0 R0 C0".to_string(),
            })
            .unwrap(),
            json!({"done": 1, "total": 4, "label": "L0 R0 C0"})
        );
        assert_eq!(
            serde_json::to_value(ApplyReport {
                applied: 2,
                verified: true,
                backup_path: None,
                errors: vec![],
            })
            .unwrap(),
            json!({"applied": 2, "verified": true, "backupPath": null, "errors": []})
        );
        assert_eq!(
            serde_json::to_value(RebootReport {
                backup_path: "/tmp/preflash.vil".to_string(),
            })
            .unwrap(),
            json!({"backupPath": "/tmp/preflash.vil"})
        );
        assert_eq!(
            serde_json::to_value(Settings::default()).unwrap(),
            json!({
                "keyTextScale": 1.0,
                "hudTextScale": 1.0,
                "hudKeySize": 54,
                "keyPressAnimation": true,
                "keySounds": false,
                "keySoundVolume": 35,
                "hudShowMode": "always",
                "hudApps": []
            })
        );
    }

    #[test]
    fn profile_default_json_contract() {
        let value = serde_json::to_value(Profile::default()).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["deviceUid"], serde_json::Value::Null);
        assert_eq!(value["layers"][0]["name"], "Base");
        assert_eq!(value["layers"][0]["color"], "#7c8cff");
        assert_eq!(value["layers"][9]["name"], "Layer 9");
        assert_eq!(value["layers"].as_array().unwrap().len(), 10);
        assert_eq!(value["keys"], json!({}));
        assert_eq!(value["macroNames"], json!({}));
        let parsed: Profile = serde_json::from_value(value).unwrap();
        assert_eq!(parsed.layers.len(), 10);
    }

    #[test]
    fn snapshot_json_contract() {
        let entry = KeyEntry {
            raw: 4,
            qmk: "KC_A".to_string(),
            action: Action::Key {
                code: "KC_A".to_string(),
            },
        };
        let snapshot = Snapshot {
            uid: "0011223344556677".to_string(),
            name: "kowgary16".to_string(),
            via_protocol: 9,
            vial_protocol: 6,
            rows: 4,
            cols: 4,
            layer_count: 1,
            keymap: vec![vec![vec![entry.clone()]]],
            encoders: vec![vec![EncoderEntry {
                ccw: entry.clone(),
                cw: entry.clone(),
            }]],
            macro_count: 16,
            macro_buffer_size: 347,
            macros: vec![vec![MacroStep::Delay { ms: 5 }]],
            tap_dances: vec![TapDance {
                on_tap: entry.clone(),
                on_hold: entry.clone(),
                on_double_tap: entry.clone(),
                on_tap_hold: entry.clone(),
                tapping_term: 175,
            }],
            combos: vec![Combo {
                keys: vec![entry.clone(), entry.clone(), entry.clone(), entry.clone()],
                output: entry,
            }],
        };
        let value = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(value["viaProtocol"], 9);
        assert_eq!(value["vialProtocol"], 6);
        assert_eq!(value["layerCount"], 1);
        assert_eq!(value["macroBufferSize"], 347);
        assert_eq!(value["tapDances"][0]["tappingTerm"], 175);
        assert_eq!(value["encoders"][0][0]["ccw"]["qmk"], "KC_A");
        assert_eq!(value["keymap"][0][0][0]["action"]["kind"], "key");
        assert_eq!(serde_json::from_value::<Snapshot>(value).unwrap(), snapshot);
    }
}
