use serde_json::{json, Map, Value};

use crate::keycode;
use crate::model::{MacroStep, Snapshot};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VilExtras {
    pub layout_options: i64,
    pub settings: Value,
    pub key_override: Value,
    pub alt_repeat_key: Value,
}

impl Default for VilExtras {
    fn default() -> Self {
        Self {
            layout_options: -1,
            settings: json!({}),
            key_override: json!([]),
            alt_repeat_key: json!([]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VilData {
    pub version: u32,
    pub uid: u64,
    pub via_protocol: u16,
    pub vial_protocol: u32,
    pub layout_options: i64,
    pub layout: Vec<Vec<Vec<i32>>>,
    pub encoder_layout: Vec<Vec<[i32; 2]>>,
    pub macros: Vec<Vec<MacroStep>>,
    pub tap_dance: Vec<(u16, u16, u16, u16, u16)>,
    pub combo: Vec<[u16; 5]>,
    pub key_override: Value,
    pub alt_repeat_key: Value,
    pub settings: Value,
}

#[derive(Debug, thiserror::Error)]
pub enum VilError {
    #[error("invalid .vil JSON: {0}")]
    Json(#[from] serde_json::Error),
}

fn uid_bytes(uid: &str) -> [u8; 8] {
    let mut bytes = [0u8; 8];
    let text = uid.as_bytes();
    if text.len() != 16 {
        return bytes;
    }
    for (index, byte) in bytes.iter_mut().enumerate() {
        let pair = std::str::from_utf8(&text[index * 2..index * 2 + 2]).unwrap_or("00");
        *byte = u8::from_str_radix(pair, 16).unwrap_or(0);
    }
    bytes
}

pub fn uid_from_hex(uid: &str) -> u64 {
    u64::from_le_bytes(uid_bytes(uid))
}

pub fn hex_from_uid(uid: u64) -> String {
    uid.to_le_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn code_name(code: &str) -> String {
    match keycode::parse_name(code) {
        Ok(raw) => keycode::name(raw),
        Err(_) => code.to_string(),
    }
}

fn macro_to_json(steps: &[MacroStep]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for step in steps {
        let (tag, code) = match step {
            MacroStep::Text { text } => {
                out.push(json!(["text", text]));
                continue;
            }
            MacroStep::Delay { ms } => {
                out.push(json!(["delay", ms]));
                continue;
            }
            MacroStep::Tap { code } => ("tap", code),
            MacroStep::Down { code } => ("down", code),
            MacroStep::Up { code } => ("up", code),
        };
        if let Some(Value::Array(last)) = out.last_mut() {
            if last.first().and_then(Value::as_str) == Some(tag) {
                last.push(json!(code_name(code)));
                continue;
            }
        }
        out.push(json!([tag, code_name(code)]));
    }
    out
}

pub fn to_vil(snapshot: &Snapshot, extras: &VilExtras) -> String {
    let layout: Vec<Value> = snapshot
        .keymap
        .iter()
        .map(|layer| {
            Value::Array(
                layer
                    .iter()
                    .map(|row| {
                        Value::Array(
                            row.iter()
                                .map(|entry| json!(keycode::name(entry.raw)))
                                .collect(),
                        )
                    })
                    .collect(),
            )
        })
        .collect();

    let encoder_layout: Vec<Value> = snapshot
        .encoders
        .iter()
        .map(|layer| {
            Value::Array(
                layer
                    .iter()
                    .map(|encoder| {
                        json!([
                            keycode::name(encoder.ccw.raw),
                            keycode::name(encoder.cw.raw)
                        ])
                    })
                    .collect(),
            )
        })
        .collect();

    let macros: Vec<Value> = snapshot
        .macros
        .iter()
        .map(|steps| Value::Array(macro_to_json(steps)))
        .collect();

    let tap_dance: Vec<Value> = snapshot
        .tap_dances
        .iter()
        .map(|dance| {
            json!([
                keycode::name(dance.on_tap.raw),
                keycode::name(dance.on_hold.raw),
                keycode::name(dance.on_double_tap.raw),
                keycode::name(dance.on_tap_hold.raw),
                dance.tapping_term
            ])
        })
        .collect();

    let combo: Vec<Value> = snapshot
        .combos
        .iter()
        .map(|combo| {
            let mut values = Vec::with_capacity(5);
            for key in &combo.keys {
                values.push(json!(keycode::name(key.raw)));
            }
            values.push(json!(keycode::name(combo.output.raw)));
            Value::Array(values)
        })
        .collect();

    let mut root = Map::new();
    root.insert("version".to_string(), json!(1));
    root.insert("uid".to_string(), json!(uid_from_hex(&snapshot.uid)));
    root.insert("layout".to_string(), Value::Array(layout));
    root.insert("encoder_layout".to_string(), Value::Array(encoder_layout));
    root.insert("layout_options".to_string(), json!(extras.layout_options));
    root.insert("macro".to_string(), Value::Array(macros));
    root.insert("vial_protocol".to_string(), json!(snapshot.vial_protocol));
    root.insert("via_protocol".to_string(), json!(snapshot.via_protocol));
    root.insert("tap_dance".to_string(), Value::Array(tap_dance));
    root.insert("combo".to_string(), Value::Array(combo));
    root.insert("key_override".to_string(), extras.key_override.clone());
    root.insert("alt_repeat_key".to_string(), extras.alt_repeat_key.clone());
    root.insert("settings".to_string(), extras.settings.clone());

    serde_json::to_string(&Value::Object(root)).expect("serializing .vil data cannot fail")
}

fn value_to_raw(value: &Value) -> i32 {
    if let Some(number) = value.as_i64() {
        if (-1..=0xFFFF).contains(&number) {
            return number as i32;
        }
        return -1;
    }
    if let Some(text) = value.as_str() {
        return i32::from(keycode::parse_name(text).unwrap_or(0));
    }
    -1
}

fn value_to_u16(value: &Value) -> u16 {
    let raw = value_to_raw(value);
    if raw < 0 {
        0
    } else {
        raw as u16
    }
}

fn value_to_code(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return code_name(text);
    }
    let raw = value_to_raw(value);
    keycode::name(if raw < 0 { 0 } else { raw as u16 })
}

fn parse_macro(value: &Value) -> Vec<MacroStep> {
    let mut steps = Vec::new();
    for step in nested_array(value) {
        steps.extend(parse_macro_step(step));
    }
    steps
}

fn parse_macro_step(value: &Value) -> Vec<MacroStep> {
    let mut steps = Vec::new();
    let Some(items) = value.as_array() else {
        return steps;
    };
    let Some(tag) = items.first().and_then(Value::as_str) else {
        return steps;
    };
    match tag {
        "text" => {
            if let Some(text) = items.get(1).and_then(Value::as_str) {
                steps.push(MacroStep::Text {
                    text: text.to_string(),
                });
            }
        }
        "tap" | "down" | "up" => {
            for item in items.iter().skip(1) {
                let code = value_to_code(item);
                steps.push(match tag {
                    "tap" => MacroStep::Tap { code },
                    "down" => MacroStep::Down { code },
                    _ => MacroStep::Up { code },
                });
            }
        }
        "delay" => {
            let ms = items
                .get(1)
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(u32::MAX as u64) as u32;
            steps.push(MacroStep::Delay { ms });
        }
        _ => {}
    }
    steps
}

fn nested_array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub fn from_vil(json_text: &str) -> Result<VilData, VilError> {
    let value: Value = serde_json::from_str(json_text)?;

    let layout = nested_array(value.get("layout").unwrap_or(&Value::Null))
        .iter()
        .map(|layer| {
            nested_array(layer)
                .iter()
                .map(|row| nested_array(row).iter().map(value_to_raw).collect())
                .collect()
        })
        .collect();

    let encoder_layout = nested_array(value.get("encoder_layout").unwrap_or(&Value::Null))
        .iter()
        .map(|layer| {
            nested_array(layer)
                .iter()
                .map(|pair| {
                    let items = nested_array(pair);
                    [
                        items.first().map(value_to_raw).unwrap_or(-1),
                        items.get(1).map(value_to_raw).unwrap_or(-1),
                    ]
                })
                .collect()
        })
        .collect();

    let macro_values = value
        .get("macro")
        .or_else(|| value.get("macros"))
        .unwrap_or(&Value::Null);
    let macros = nested_array(macro_values).iter().map(parse_macro).collect();

    let tap_dance = nested_array(value.get("tap_dance").unwrap_or(&Value::Null))
        .iter()
        .map(|entry| {
            let items = nested_array(entry);
            (
                items.first().map(value_to_u16).unwrap_or(0),
                items.get(1).map(value_to_u16).unwrap_or(0),
                items.get(2).map(value_to_u16).unwrap_or(0),
                items.get(3).map(value_to_u16).unwrap_or(0),
                items.get(4).map(value_to_u16).unwrap_or(0),
            )
        })
        .collect();

    let combo = nested_array(value.get("combo").unwrap_or(&Value::Null))
        .iter()
        .map(|entry| {
            let items = nested_array(entry);
            let mut values = [0u16; 5];
            for (slot, item) in items.iter().take(5).enumerate() {
                values[slot] = value_to_u16(item);
            }
            values
        })
        .collect();

    Ok(VilData {
        version: value.get("version").and_then(Value::as_u64).unwrap_or(1) as u32,
        uid: value.get("uid").and_then(Value::as_u64).unwrap_or(0),
        via_protocol: value
            .get("via_protocol")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u16,
        vial_protocol: value
            .get("vial_protocol")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
        layout_options: value
            .get("layout_options")
            .and_then(Value::as_i64)
            .unwrap_or(-1),
        layout,
        encoder_layout,
        macros,
        tap_dance,
        combo,
        key_override: value
            .get("key_override")
            .cloned()
            .unwrap_or_else(|| json!([])),
        alt_repeat_key: value
            .get("alt_repeat_key")
            .cloned()
            .unwrap_or_else(|| json!([])),
        settings: value.get("settings").cloned().unwrap_or_else(|| json!({})),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keycode::entry;
    use crate::model::{Combo, EncoderEntry, Snapshot};
    use crate::vial::mock::MockDevice;
    use crate::vial::{macros, VialClient};

    fn mock_snapshot() -> Snapshot {
        let mut client = VialClient::new(MockDevice::padlet());
        let (vial_protocol, uid) = client.keyboard_id().unwrap();
        let via_protocol = client.via_protocol().unwrap();
        let layer_count = client.layer_count().unwrap();
        let (rows, cols) = (4u8, 4u8);
        let keymap = client.read_keymap(layer_count, rows, cols).unwrap();

        let mut encoders = Vec::new();
        for layer in 0..layer_count {
            let [ccw, cw] = client.get_encoder(layer, 0).unwrap();
            encoders.push(vec![EncoderEntry {
                ccw: entry(ccw),
                cw: entry(cw),
            }]);
        }

        let macro_count = client.macro_count().unwrap();
        let macro_buffer_size = client.macro_buffer_size().unwrap();
        let macro_buffer = client.read_macro_buffer().unwrap();
        let macros = macros::parse(&macro_buffer, macro_count as usize);

        let counts = client.dynamic_entry_counts().unwrap();
        let tap_dances = (0..counts.tap_dance)
            .map(|index| client.get_tap_dance(index).unwrap())
            .collect();
        let combos: Vec<Combo> = (0..counts.combo)
            .map(|index| client.get_combo(index).unwrap())
            .collect();

        Snapshot {
            uid: uid.iter().map(|byte| format!("{byte:02x}")).collect(),
            name: "kowgary16".to_string(),
            via_protocol,
            vial_protocol,
            rows,
            cols,
            layer_count,
            keymap,
            encoders,
            macro_count,
            macro_buffer_size,
            macros,
            tap_dances,
            combos,
        }
    }

    #[test]
    fn mock_snapshot_round_trips_through_vil() {
        let snapshot = mock_snapshot();
        assert_eq!(snapshot.uid, "1032547698badcfe");
        assert_eq!(snapshot.vial_protocol, 6);
        assert_eq!(snapshot.via_protocol, 9);
        let text = to_vil(&snapshot, &VilExtras::default());
        let json: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["layout"][0][0][0], "RGUI(KC_C)");
        assert_eq!(json["layout"][0][0][1], "LGUI(KC_V)");
        assert_eq!(json["layout"][0][0][3], "KC_NO");
        assert_eq!(json["layout"][2][3][3], "KC_TRNS");
        assert_eq!(json["encoder_layout"][0][0][0], "KC_VOLD");
        assert_eq!(json["encoder_layout"][0][0][1], "KC_VOLU");
        assert_eq!(
            json["macro"][0][0],
            json!(["down", "KC_LGUI", "KC_LALT", "KC_3"])
        );
        assert_eq!(
            json["macro"][0][1],
            json!(["up", "KC_LGUI", "KC_LALT", "KC_3"])
        );
        assert_eq!(json["tap_dance"][0][4], 200);
        assert_eq!(json["combo"][0][4], "LGUI(KC_ENTER)");
        assert_eq!(json["layout_options"], -1);
        assert_eq!(json["key_override"], json!([]));
        assert_eq!(json["alt_repeat_key"], json!([]));
        assert_eq!(json["settings"], json!({}));

        let data = from_vil(&text).unwrap();
        assert_eq!(data.version, 1);
        assert_eq!(data.uid, uid_from_hex("1032547698badcfe"));
        assert_eq!(data.via_protocol, 9);
        assert_eq!(data.vial_protocol, 6);
        assert_eq!(data.layout_options, -1);
        assert_eq!(data.layout.len(), snapshot.layer_count as usize);
        for layer in 0..snapshot.layer_count as usize {
            for row in 0..snapshot.rows as usize {
                for col in 0..snapshot.cols as usize {
                    assert_eq!(
                        data.layout[layer][row][col],
                        i32::from(snapshot.keymap[layer][row][col].raw),
                        "layout mismatch at {layer}/{row}/{col}"
                    );
                }
            }
        }
        assert_eq!(data.encoder_layout.len(), snapshot.encoders.len());
        for (layer, encoders) in snapshot.encoders.iter().enumerate() {
            assert_eq!(
                data.encoder_layout[layer][0],
                [
                    i32::from(encoders[0].ccw.raw),
                    i32::from(encoders[0].cw.raw)
                ]
            );
        }
        assert_eq!(data.macros, snapshot.macros);
        assert_eq!(data.tap_dance.len(), snapshot.tap_dances.len());
        for (index, dance) in snapshot.tap_dances.iter().enumerate() {
            assert_eq!(
                data.tap_dance[index],
                (
                    dance.on_tap.raw,
                    dance.on_hold.raw,
                    dance.on_double_tap.raw,
                    dance.on_tap_hold.raw,
                    dance.tapping_term
                )
            );
        }
        assert_eq!(data.combo.len(), snapshot.combos.len());
        for (index, combo) in snapshot.combos.iter().enumerate() {
            assert_eq!(
                data.combo[index],
                [
                    combo.keys[0].raw,
                    combo.keys[1].raw,
                    combo.keys[2].raw,
                    combo.keys[3].raw,
                    combo.output.raw
                ]
            );
        }
        assert_eq!(data.settings, json!({}));
        assert_eq!(data.key_override, json!([]));
        assert_eq!(data.alt_repeat_key, json!([]));
    }

    #[test]
    fn imports_integer_and_absent_entries() {
        let text = r#"{
            "version": 1,
            "uid": 12345,
            "via_protocol": 9,
            "vial_protocol": 6,
            "layout": [[[6214, -1, 2073]], [[1, 1, 1]]],
            "encoder_layout": [[[-1, 2073]]],
            "macro": [[["tap", "KC_A", 31744], ["text", "hi"], ["delay", 42], ["down", "KC_LCTL"], ["up", "KC_LCTL"]]],
            "tap_dance": [[6, 0, 2073, 0, 175]],
            "combo": [[4, 5, 6, 7, 2088]],
            "layout_options": -1
        }"#;
        let data = from_vil(text).unwrap();
        assert_eq!(data.uid, 12345);
        assert_eq!(
            data.layout,
            vec![vec![vec![6214, -1, 2073]], vec![vec![1, 1, 1]]]
        );
        assert_eq!(data.encoder_layout, vec![vec![[-1, 2073]]]);
        assert_eq!(data.macros.len(), 1);
        assert_eq!(
            data.macros[0],
            vec![
                MacroStep::Tap {
                    code: "KC_A".to_string()
                },
                MacroStep::Tap {
                    code: "QK_BOOT".to_string()
                },
                MacroStep::Text {
                    text: "hi".to_string()
                },
                MacroStep::Delay { ms: 42 },
                MacroStep::Down {
                    code: "KC_LCTRL".to_string()
                },
                MacroStep::Up {
                    code: "KC_LCTRL".to_string()
                },
            ]
        );
        assert_eq!(data.tap_dance, vec![(6, 0, 2073, 0, 175)]);
        assert_eq!(data.combo, vec![[4, 5, 6, 7, 2088]]);
        assert_eq!(data.layout_options, -1);
    }

    #[test]
    fn uid_hex_helpers_are_little_endian() {
        assert_eq!(uid_from_hex("1032547698badcfe"), 0xFEDCBA9876543210);
        assert_eq!(hex_from_uid(0xFEDCBA9876543210), "1032547698badcfe");
        assert_eq!(uid_from_hex("not hex"), 0);
    }

    #[test]
    fn invalid_json_is_reported() {
        assert!(from_vil("{").is_err());
    }
}
