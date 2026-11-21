mod table;

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::model::{Action, KeyEntry, KeyGroup, KeycodeInfo, LayerOp, Mod, ModSet};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CodecError {
    #[error("unknown keycode name: {0}")]
    UnknownName(String),
    #[error("not a basic keycode: {0}")]
    NotBasic(String),
    #[error("modifier set is empty")]
    EmptyMods,
    #[error("layer out of range: {0}")]
    LayerOutOfRange(u8),
    #[error("macro delay is too large: {0} ms")]
    DelayTooLarge(u32),
    #[error("macro buffer needs {needed} bytes but the device only has {capacity}")]
    BufferTooLarge { needed: usize, capacity: usize },
}

fn exact() -> &'static HashMap<u16, &'static table::Entry> {
    static MAP: OnceLock<HashMap<u16, &'static table::Entry>> = OnceLock::new();
    MAP.get_or_init(|| {
        table::ENTRIES
            .iter()
            .map(|entry| (entry.raw, entry))
            .collect()
    })
}

fn names() -> &'static HashMap<&'static str, u16> {
    static MAP: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for entry in table::ENTRIES {
            map.entry(entry.name).or_insert(entry.raw);
        }
        for entry in table::ENTRIES {
            for alias in entry.aliases {
                map.entry(*alias).or_insert(entry.raw);
            }
        }
        for entry in table::ENTRIES {
            if let Some(prefix) = entry.name.strip_suffix("(kc)") {
                map.entry(prefix).or_insert(entry.raw);
            }
            for alias in entry.aliases {
                if let Some(prefix) = alias.strip_suffix("(kc)") {
                    map.entry(prefix).or_insert(entry.raw);
                }
            }
        }
        map
    })
}

fn templates() -> &'static HashMap<&'static str, u16> {
    static MAP: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for entry in table::ENTRIES {
            if let Some(prefix) = entry.name.strip_suffix("(kc)") {
                map.entry(prefix).or_insert(entry.raw);
            }
            for alias in entry.aliases {
                if let Some(prefix) = alias.strip_suffix("(kc)") {
                    map.entry(prefix).or_insert(entry.raw);
                }
            }
        }
        map
    })
}

fn masked_bases() -> &'static HashSet<u16> {
    static SET: OnceLock<HashSet<u16>> = OnceLock::new();
    SET.get_or_init(|| {
        table::ENTRIES
            .iter()
            .filter(|entry| entry.name.ends_with("(kc)"))
            .map(|entry| entry.raw)
            .collect()
    })
}

fn mods_from_bits(bits: u8) -> ModSet {
    let mut mods = Vec::new();
    if bits & 0x01 != 0 {
        mods.push(Mod::Ctrl);
    }
    if bits & 0x02 != 0 {
        mods.push(Mod::Shift);
    }
    if bits & 0x04 != 0 {
        mods.push(Mod::Alt);
    }
    if bits & 0x08 != 0 {
        mods.push(Mod::Gui);
    }
    ModSet {
        mods,
        right: bits & 0x10 != 0,
    }
}

fn bits_from_mods(mods: &ModSet) -> Result<u8, CodecError> {
    if mods.mods.is_empty() {
        return Err(CodecError::EmptyMods);
    }
    let mut bits = 0u8;
    for modifier in &mods.mods {
        bits |= match modifier {
            Mod::Ctrl => 0x01,
            Mod::Shift => 0x02,
            Mod::Alt => 0x04,
            Mod::Gui => 0x08,
        };
    }
    if mods.right {
        bits |= 0x10;
    }
    Ok(bits)
}

fn basic_bits(code: &str) -> Result<u16, CodecError> {
    let value = parse_name(code)?;
    if value > 0x00FF {
        return Err(CodecError::NotBasic(code.to_string()));
    }
    Ok(value)
}

fn layer_number(layer: u8, max: u8) -> Result<u16, CodecError> {
    if layer > max {
        return Err(CodecError::LayerOutOfRange(layer));
    }
    Ok(u16::from(layer))
}

fn parse_hex(text: &str) -> Option<Result<u16, CodecError>> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))?;
    if digits.is_empty() || digits.len() > 4 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(Err(CodecError::UnknownName(text.to_string())));
    }
    Some(u16::from_str_radix(digits, 16).map_err(|_| CodecError::UnknownName(text.to_string())))
}

fn split_call(text: &str) -> Option<(&str, &str)> {
    let open = text.find('(')?;
    let inner = text.strip_suffix(')')?;
    if open + 1 > inner.len() {
        return None;
    }
    Some((&text[..open], &inner[open + 1..]))
}

fn parse_small(text: &str, max: u8) -> Option<u8> {
    if text.is_empty() || text.len() > 3 || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse::<u8>().ok().filter(|value| *value <= max)
}

fn layer_op_base(op: &str) -> Option<u16> {
    Some(match op {
        "MO" => 0x5220,
        "DF" => 0x5240,
        "TG" => 0x5260,
        "TT" => 0x52C0,
        "OSL" => 0x5280,
        "TO" => 0x5200,
        "PDF" => 0x52E0,
        _ => return None,
    })
}

fn lt_prefix(text: &str) -> Option<u8> {
    parse_small(text.strip_prefix("LT")?, 15)
}

fn parse_dynamic_call(prefix: &str, inner: &str) -> Option<Result<u16, CodecError>> {
    if prefix == "TD" {
        return Some(match parse_small(inner, u8::MAX) {
            Some(index) => Ok(0x5700 | u16::from(index)),
            None => Err(CodecError::UnknownName(format!("TD({inner})"))),
        });
    }
    if let Some(base) = layer_op_base(prefix) {
        return Some(match parse_small(inner, 31) {
            Some(layer) => Ok(base | u16::from(layer)),
            None => Err(CodecError::UnknownName(format!("{prefix}({inner})"))),
        });
    }
    if let Some(layer) = lt_prefix(prefix) {
        return Some(match parse_name(inner) {
            Ok(code) => Ok(0x4000 | (u16::from(layer) << 8) | (code & 0xFF)),
            Err(error) => Err(error),
        });
    }
    None
}

fn parse_bare_dynamic(text: &str) -> Option<Result<u16, CodecError>> {
    if let Some(index) = text.strip_prefix('M') {
        if !index.is_empty() && index.chars().all(|c| c.is_ascii_digit()) && index.len() <= 3 {
            return Some(match index.parse::<u8>() {
                Ok(index) => Ok(0x7700 | u16::from(index)),
                Err(_) => Err(CodecError::UnknownName(text.to_string())),
            });
        }
    }
    if let Some(layer) = text.strip_prefix("LT") {
        if !layer.is_empty() && layer.chars().all(|c| c.is_ascii_digit()) && layer.len() <= 2 {
            return Some(match parse_small(layer, 15) {
                Some(layer) => Ok(0x4000 | (u16::from(layer) << 8)),
                None => Err(CodecError::UnknownName(text.to_string())),
            });
        }
    }
    None
}

pub fn parse_name(name: &str) -> Result<u16, CodecError> {
    let text = name.trim();
    if text.is_empty() {
        return Err(CodecError::UnknownName(name.to_string()));
    }
    if let Some(value) = parse_hex(text) {
        return value;
    }
    if let Some(value) = names().get(text) {
        return Ok(*value);
    }
    if let Some((prefix, inner)) = split_call(text) {
        if let Some(value) = parse_dynamic_call(prefix, inner) {
            return value;
        }
        if let Some(base) = templates().get(prefix) {
            return Ok(base | parse_name(inner)?);
        }
    }
    if let Some(value) = parse_bare_dynamic(text) {
        return value;
    }
    Err(CodecError::UnknownName(name.to_string()))
}

pub fn name(code: u16) -> String {
    match code {
        0x7700..=0x77FF => return format!("M{}", code & 0xFF),
        0x5700..=0x57FF => return format!("TD({})", code & 0xFF),
        0x4000..=0x4FFF if exact().contains_key(&(code & 0x00FF)) => {
            return format!("LT{}({})", (code >> 8) & 0x0F, name(code & 0xFF));
        }
        0x5200..=0x521F => return format!("TO({})", code & 0x1F),
        0x5220..=0x523F => return format!("MO({})", code & 0x1F),
        0x5240..=0x525F => return format!("DF({})", code & 0x1F),
        0x5260..=0x527F => return format!("TG({})", code & 0x1F),
        0x5280..=0x529F => return format!("OSL({})", code & 0x1F),
        0x52C0..=0x52DF => return format!("TT({})", code & 0x1F),
        0x52E0..=0x52FF => return format!("PDF({})", code & 0x1F),
        _ => {}
    }
    let base = code & 0xFF00;
    if masked_bases().contains(&base) {
        if let Some(outer) = exact().get(&base) {
            if exact().contains_key(&(code & 0x00FF)) {
                return outer.name.replace("kc", &name(code & 0x00FF));
            }
        }
    }
    if let Some(entry) = exact().get(&code) {
        return entry.name.to_string();
    }
    format!("0x{code:04X}")
}

fn decode_modified(code: u16, base: u16) -> Action {
    let bits = ((code >> 8) & 0x1F) as u8;
    if bits & 0x0F == 0 {
        return Action::Raw { value: code };
    }
    let action = |mods: ModSet| {
        let basic = name(code & 0x00FF);
        if base == 0x0100 {
            Action::Shortcut { mods, code: basic }
        } else {
            Action::ModTap { mods, code: basic }
        }
    };
    action(mods_from_bits(bits))
}

fn decode_one_shot_mod(code: u16) -> Action {
    let bits = (code & 0x1F) as u8;
    if bits & 0x0F == 0 {
        return Action::Raw { value: code };
    }
    Action::OneShotMod {
        mods: mods_from_bits(bits),
    }
}

fn decode_layer_mod(code: u16) -> Action {
    let bits = (code & 0x1F) as u8;
    if bits & 0x0F == 0 {
        return Action::Raw { value: code };
    }
    Action::LayerMod {
        layer: ((code >> 5) & 0x0F) as u8,
        mods: mods_from_bits(bits),
    }
}

pub fn decode(code: u16) -> Action {
    match code {
        0x0000 => Action::None,
        0x0001 => Action::Transparent,
        0x0002..=0x00FF => match exact().get(&code) {
            Some(entry) => Action::Key {
                code: entry.name.to_string(),
            },
            None => Action::Raw { value: code },
        },
        0x0100..=0x1FFF => decode_modified(code, 0x0100),
        0x2000..=0x3FFF => decode_modified(code, 0x2000),
        0x4000..=0x4FFF => Action::LayerTap {
            layer: ((code >> 8) & 0x0F) as u8,
            code: name(code & 0x00FF),
        },
        0x5000..=0x51FF => decode_layer_mod(code),
        0x5200..=0x521F => Action::Layer {
            op: LayerOp::To,
            layer: (code & 0x1F) as u8,
        },
        0x5220..=0x523F => Action::Layer {
            op: LayerOp::Mo,
            layer: (code & 0x1F) as u8,
        },
        0x5240..=0x525F => Action::Layer {
            op: LayerOp::Df,
            layer: (code & 0x1F) as u8,
        },
        0x5260..=0x527F => Action::Layer {
            op: LayerOp::Tg,
            layer: (code & 0x1F) as u8,
        },
        0x5280..=0x529F => Action::Layer {
            op: LayerOp::Osl,
            layer: (code & 0x1F) as u8,
        },
        0x52A0..=0x52BF => decode_one_shot_mod(code),
        0x52C0..=0x52DF => Action::Layer {
            op: LayerOp::Tt,
            layer: (code & 0x1F) as u8,
        },
        0x5700..=0x57FF => Action::TapDance {
            index: (code & 0xFF) as u8,
        },
        0x7700..=0x77FF => Action::Macro {
            index: (code & 0xFF) as u8,
        },
        _ => Action::Raw { value: code },
    }
}

pub fn encode(action: &Action) -> Result<u16, CodecError> {
    Ok(match action {
        Action::None => 0x0000,
        Action::Transparent => 0x0001,
        Action::Key { code } => basic_bits(code)?,
        Action::Shortcut { mods, code } => {
            let bits = bits_from_mods(mods)?;
            (u16::from(bits) << 8) | basic_bits(code)?
        }
        Action::ModTap { mods, code } => {
            let bits = bits_from_mods(mods)?;
            0x2000 | (u16::from(bits) << 8) | basic_bits(code)?
        }
        Action::OneShotMod { mods } => 0x52A0 | u16::from(bits_from_mods(mods)?),
        Action::Layer { op, layer } => {
            let layer = layer_number(*layer, 31)?;
            let base = match op {
                LayerOp::Mo => 0x5220,
                LayerOp::Tg => 0x5260,
                LayerOp::To => 0x5200,
                LayerOp::Df => 0x5240,
                LayerOp::Osl => 0x5280,
                LayerOp::Tt => 0x52C0,
            };
            base | layer
        }
        Action::LayerTap { layer, code } => {
            let layer = layer_number(*layer, 15)?;
            0x4000 | (layer << 8) | basic_bits(code)?
        }
        Action::LayerMod { layer, mods } => {
            let layer = layer_number(*layer, 15)?;
            0x5000 | (layer << 5) | u16::from(bits_from_mods(mods)?)
        }
        Action::Macro { index } => 0x7700 | u16::from(*index),
        Action::TapDance { index } => 0x5700 | u16::from(*index),
        Action::Raw { value } => *value,
    })
}

pub fn entry(code: u16) -> KeyEntry {
    KeyEntry {
        raw: code,
        qmk: name(code),
        action: decode(code),
    }
}

fn generated_catalog() -> Vec<KeycodeInfo> {
    let mut entries = Vec::new();
    let ops = [
        LayerOp::Mo,
        LayerOp::Tg,
        LayerOp::To,
        LayerOp::Df,
        LayerOp::Osl,
        LayerOp::Tt,
    ];
    for op in ops {
        for layer in 0..32u8 {
            let raw =
                encode(&Action::Layer { op, layer }).expect("generated layer keycode encodes");
            entries.push(KeycodeInfo {
                qmk: name(raw),
                raw,
                group: KeyGroup::Other,
                aliases: Vec::new(),
            });
        }
    }
    for layer in 0..16u8 {
        let raw = 0x4000 | (u16::from(layer) << 8);
        entries.push(KeycodeInfo {
            qmk: format!("LT{layer}(kc)"),
            raw,
            group: KeyGroup::Other,
            aliases: Vec::new(),
        });
    }
    entries
}

pub fn catalog() -> Vec<KeycodeInfo> {
    let mut entries: Vec<KeycodeInfo> = table::ENTRIES
        .iter()
        .map(|entry| KeycodeInfo {
            qmk: entry.name.to_string(),
            raw: entry.raw,
            group: entry.group,
            aliases: entry
                .aliases
                .iter()
                .map(|alias| (*alias).to_string())
                .collect(),
        })
        .collect();
    entries.extend(generated_catalog());
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(list: &[Mod], right: bool) -> ModSet {
        ModSet {
            mods: list.to_vec(),
            right,
        }
    }

    fn shortcut(list: &[Mod], right: bool, code: &str) -> Action {
        Action::Shortcut {
            mods: mods(list, right),
            code: code.to_string(),
        }
    }

    fn assert_keycode(raw: u16, expected: Action, expected_name: &str) {
        assert_eq!(decode(raw), expected, "decode(0x{raw:04X})");
        assert_eq!(name(raw), expected_name, "name(0x{raw:04X})");
        assert_eq!(encode(&expected).unwrap(), raw, "encode(0x{raw:04X})");
        assert_eq!(
            parse_name(expected_name).unwrap(),
            raw,
            "parse_name({expected_name})"
        );
    }

    #[test]
    fn device_keycode_vectors() {
        assert_keycode(0x1806, shortcut(&[Mod::Gui], true, "KC_C"), "RGUI(KC_C)");
        assert_keycode(0x0819, shortcut(&[Mod::Gui], false, "KC_V"), "LGUI(KC_V)");
        assert_keycode(
            0x0828,
            shortcut(&[Mod::Gui], false, "KC_ENTER"),
            "LGUI(KC_ENTER)",
        );
        assert_keycode(0x7700, Action::Macro { index: 0 }, "M0");
        assert_keycode(
            0x02E3,
            shortcut(&[Mod::Shift], false, "KC_LGUI"),
            "LSFT(KC_LGUI)",
        );
        assert_keycode(
            0x5200,
            Action::Layer {
                op: LayerOp::To,
                layer: 0,
            },
            "TO(0)",
        );
        assert_keycode(0x0001, Action::Transparent, "KC_TRNS");
        assert_keycode(0x0000, Action::None, "KC_NO");
        assert_keycode(
            0x5221,
            Action::Layer {
                op: LayerOp::Mo,
                layer: 1,
            },
            "MO(1)",
        );
        assert_keycode(
            0x4105,
            Action::LayerTap {
                layer: 1,
                code: "KC_B".to_string(),
            },
            "LT1(KC_B)",
        );
        assert_keycode(0x5701, Action::TapDance { index: 1 }, "TD(1)");
        assert_keycode(
            0x0A1D,
            shortcut(&[Mod::Shift, Mod::Gui], false, "KC_Z"),
            "SGUI(KC_Z)",
        );
    }

    #[test]
    fn extra_keycode_vectors() {
        assert_keycode(
            0x5220,
            Action::Layer {
                op: LayerOp::Mo,
                layer: 0,
            },
            "MO(0)",
        );
        assert_keycode(0x7C00, Action::Raw { value: 0x7C00 }, "QK_BOOT");
        assert_keycode(
            0x00CD,
            Action::Key {
                code: "KC_MS_U".to_string(),
            },
            "KC_MS_U",
        );
        assert_keycode(
            0x00AE,
            Action::Key {
                code: "KC_MPLY".to_string(),
            },
            "KC_MPLY",
        );
        assert_keycode(
            0x00E0,
            Action::Key {
                code: "KC_LCTRL".to_string(),
            },
            "KC_LCTRL",
        );
        assert_keycode(
            0x003A,
            Action::Key {
                code: "KC_F1".to_string(),
            },
            "KC_F1",
        );
        assert_keycode(
            0x0200,
            shortcut(&[Mod::Shift], false, "KC_NO"),
            "LSFT(KC_NO)",
        );
    }

    #[test]
    fn decode_encode_round_trip_for_all_u16_keycodes() {
        let mut checked = 0usize;
        for raw in 0u16..=0x7FFF {
            let action = decode(raw);
            if matches!(action, Action::Raw { .. }) {
                continue;
            }
            assert_eq!(
                encode(&action).unwrap(),
                raw,
                "round trip failed for 0x{raw:04X} ({action:?})"
            );
            checked += 1;
        }
        assert!(
            checked > 15_000,
            "expected a large non-raw range, checked {checked}"
        );
    }

    #[test]
    fn catalog_names_round_trip() {
        let entries = catalog();
        assert!(entries.iter().any(|entry| entry.qmk == "QK_BOOT"));
        assert!(entries.iter().any(|entry| entry.qmk == "KC_MS_U"));
        assert!(entries.iter().any(|entry| entry.qmk == "MO(1)"));
        assert!(entries.iter().any(|entry| entry.group == KeyGroup::Mouse));
        for entry in entries {
            let named = name(entry.raw);
            assert_eq!(
                parse_name(&named).unwrap(),
                entry.raw,
                "{} ({named})",
                entry.qmk
            );
        }
    }

    #[test]
    fn parse_aliases_and_expressions() {
        assert_eq!(parse_name("KC_TRANSPARENT").unwrap(), 0x0001);
        assert_eq!(parse_name("KC_LCTL").unwrap(), 0x00E0);
        assert_eq!(parse_name("KC_BSPC").unwrap(), 0x002A);
        assert_eq!(parse_name("LCS(KC_C)").unwrap(), 0x0306);
        assert_eq!(parse_name("LSFT(LGUI(KC_Z))").unwrap(), 0x0A1D);
        assert_eq!(parse_name("LGUI").unwrap(), 0x0800);
        assert_eq!(parse_name("LT2").unwrap(), 0x4200);
        assert_eq!(parse_name("0x1806").unwrap(), 0x1806);
        assert_eq!(parse_name("0X0828").unwrap(), 0x0828);
        assert!(parse_name("DEFINITELY_NOT_A_KEYCODE").is_err());
        assert!(parse_name("0xZZZZ").is_err());
    }

    #[test]
    fn encode_rejects_invalid_actions() {
        assert_eq!(
            encode(&Action::Shortcut {
                mods: mods(&[], false),
                code: "KC_A".to_string()
            }),
            Err(CodecError::EmptyMods)
        );
        assert_eq!(
            encode(&Action::Shortcut {
                mods: mods(&[Mod::Gui], false),
                code: "QK_BOOT".to_string()
            }),
            Err(CodecError::NotBasic("QK_BOOT".to_string()))
        );
        assert_eq!(
            encode(&Action::Layer {
                op: LayerOp::To,
                layer: 32
            }),
            Err(CodecError::LayerOutOfRange(32))
        );
        assert_eq!(
            encode(&Action::LayerTap {
                layer: 16,
                code: "KC_A".to_string()
            }),
            Err(CodecError::LayerOutOfRange(16))
        );
    }

    #[test]
    fn right_side_modifiers_round_trip() {
        let raw = 0x1B06;
        let action = decode(raw);
        assert_eq!(
            action,
            shortcut(&[Mod::Ctrl, Mod::Shift, Mod::Gui], true, "KC_C")
        );
        assert_eq!(encode(&action).unwrap(), raw);
        assert_eq!(name(raw), "0x1B06");
    }
}
