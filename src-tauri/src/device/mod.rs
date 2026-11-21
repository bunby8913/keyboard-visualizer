pub mod hid;
pub(crate) mod worker;

use serde_json::Value;

use crate::model::{Combo, EncoderEntry, Snapshot, TapDance};
use crate::vial::{macros, Transport, VialClient, VialError};

pub use hid::HidTransport;
pub use worker::WorkerHandle;

fn matrix_size(json: &Value) -> Result<(u8, u8), VialError> {
    let rows = json
        .get("matrix")
        .and_then(|matrix| matrix.get("rows"))
        .and_then(Value::as_u64)
        .filter(|value| (1..=255).contains(value))
        .ok_or_else(|| VialError::Definition("missing matrix rows".to_string()))?;
    let cols = json
        .get("matrix")
        .and_then(|matrix| matrix.get("cols"))
        .and_then(Value::as_u64)
        .filter(|value| (1..=255).contains(value))
        .ok_or_else(|| VialError::Definition("missing matrix cols".to_string()))?;
    Ok((rows as u8, cols as u8))
}

fn encoder_count(json: &Value) -> u8 {
    let mut indices: Vec<u8> = Vec::new();
    let Some(rows) = json
        .get("layouts")
        .and_then(|layouts| layouts.get("keymap"))
        .and_then(Value::as_array)
    else {
        return 0;
    };
    for row in rows {
        let Some(items) = row.as_array() else {
            continue;
        };
        for item in items {
            let Some(text) = item.as_str() else {
                continue;
            };
            let parts: Vec<&str> = text.split('\n').collect();
            if parts.len() < 10 || parts[9] != "e" {
                continue;
            }
            let index = parts[0]
                .split(',')
                .next()
                .and_then(|index| index.trim().parse::<u8>().ok());
            if let Some(index) = index {
                if !indices.contains(&index) {
                    indices.push(index);
                }
            }
        }
    }
    indices.len().min(255) as u8
}

fn read_encoders<T: Transport>(
    client: &mut VialClient<T>,
    layer_count: u8,
    encoder_count: u8,
) -> Result<Vec<Vec<EncoderEntry>>, VialError> {
    let mut encoders = Vec::with_capacity(layer_count as usize);
    for layer in 0..layer_count {
        let mut entries = Vec::with_capacity(encoder_count as usize);
        for index in 0..encoder_count {
            let [ccw, cw] = client.get_encoder(layer, index)?;
            entries.push(EncoderEntry {
                ccw: crate::keycode::entry(ccw),
                cw: crate::keycode::entry(cw),
            });
        }
        encoders.push(entries);
    }
    Ok(encoders)
}

pub fn read_snapshot<T: Transport>(
    client: &mut VialClient<T>,
    name: &str,
) -> Result<Snapshot, VialError> {
    let (vial_protocol, uid) = client.keyboard_id()?;
    let via_protocol = client.via_protocol()?;
    let layer_count = client.layer_count()?;
    let definition = client.definition()?;
    let (rows, cols) = matrix_size(&definition.json)?;
    let encoder_count = encoder_count(&definition.json);
    let keymap = client.read_keymap(layer_count, rows, cols)?;
    let encoders = read_encoders(client, layer_count, encoder_count)?;
    let macro_count = client.macro_count()?;
    let macro_buffer_size = client.macro_buffer_size()?;
    let macro_buffer = client.read_macro_buffer()?;
    let parsed_macros = macros::parse(&macro_buffer, macro_count as usize);
    let counts = client.dynamic_entry_counts()?;
    let tap_dances = (0..counts.tap_dance)
        .map(|index| client.get_tap_dance(index))
        .collect::<Result<Vec<TapDance>, VialError>>()?;
    let combos = (0..counts.combo)
        .map(|index| client.get_combo(index))
        .collect::<Result<Vec<Combo>, VialError>>()?;

    Ok(Snapshot {
        uid: uid.iter().map(|byte| format!("{byte:02x}")).collect(),
        name: name.to_string(),
        via_protocol,
        vial_protocol,
        rows,
        cols,
        layer_count,
        keymap,
        encoders,
        macro_count,
        macro_buffer_size,
        macros: parsed_macros,
        tap_dances,
        combos,
    })
}

pub fn refresh_snapshot<T: Transport>(
    client: &mut VialClient<T>,
    snapshot: &mut Snapshot,
) -> Result<(), VialError> {
    snapshot.keymap = client.read_keymap(snapshot.layer_count, snapshot.rows, snapshot.cols)?;
    let encoder_count = snapshot.encoders.first().map(Vec::len).unwrap_or_default() as u8;
    snapshot.encoders = read_encoders(client, snapshot.layer_count, encoder_count)?;
    let buffer = client.read_macro_buffer()?;
    snapshot.macros = macros::parse(&buffer, snapshot.macro_count as usize);
    snapshot.tap_dances = (0..snapshot.tap_dances.len() as u8)
        .map(|index| client.get_tap_dance(index))
        .collect::<Result<Vec<TapDance>, VialError>>()?;
    snapshot.combos = (0..snapshot.combos.len() as u8)
        .map(|index| client.get_combo(index))
        .collect::<Result<Vec<Combo>, VialError>>()?;
    Ok(())
}

pub fn is_transport_error(error: &VialError) -> bool {
    matches!(error, VialError::Transport(_) | VialError::Io(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vial::mock::MockDevice;

    #[test]
    fn reads_full_mock_snapshot() {
        let mut client = VialClient::new(MockDevice::padlet());
        let snapshot = read_snapshot(&mut client, "kowgary16").unwrap();
        assert_eq!(snapshot.name, "kowgary16");
        assert_eq!(snapshot.uid, "1032547698badcfe");
        assert_eq!(snapshot.via_protocol, 9);
        assert_eq!(snapshot.vial_protocol, 6);
        assert_eq!(snapshot.rows, 4);
        assert_eq!(snapshot.cols, 4);
        assert_eq!(snapshot.layer_count, 10);
        assert_eq!(snapshot.macro_count, 16);
        assert_eq!(snapshot.macro_buffer_size, 347);
        assert_eq!(snapshot.macros.len(), 16);
        assert_eq!(snapshot.tap_dances.len(), 8);
        assert_eq!(snapshot.combos.len(), 8);
        assert_eq!(snapshot.encoders.len(), 10);
        assert_eq!(snapshot.encoders[0].len(), 1);
        assert_eq!(snapshot.encoders[0][0].ccw.raw, 0x00AA);
        assert_eq!(snapshot.encoders[0][0].cw.raw, 0x00A9);
        assert_eq!(snapshot.keymap[1][3][3].raw, 0x5200);
    }

    #[test]
    fn refreshes_mutated_snapshot() {
        let mut client = VialClient::new(MockDevice::padlet());
        let mut snapshot = read_snapshot(&mut client, "kowgary16").unwrap();
        client.set_keycode(0, 0, 0, 0x0005).unwrap();
        client.transport_mut().tap_dances[0][0] = 0x0006;
        refresh_snapshot(&mut client, &mut snapshot).unwrap();
        assert_eq!(snapshot.keymap[0][0][0].raw, 0x0005);
        assert_eq!(snapshot.tap_dances[0].on_tap.raw, 0x0006);
    }

    #[test]
    fn mock_definition_has_one_encoder() {
        let mut client = VialClient::new(MockDevice::padlet());
        let definition = client.definition().unwrap();
        assert_eq!(encoder_count(&definition.json), 1);
    }

    #[test]
    fn encoder_count_parses_keymap_rows() {
        let json: Value = serde_json::from_str(
            r#"{"layouts":{"keymap":[["0,0\n\n\n\n\n\n\n\n\ne","0,1\n\n\n\n\n\n\n\n\ne",{"x":0.25},"1,0\n\n\n\n\n\n\n\n\ne"],["2,0","2,1"]]}}"#,
        )
        .unwrap();
        assert_eq!(encoder_count(&json), 2);

        let none: Value =
            serde_json::from_str(r#"{"layouts":{"keymap":[["0,0","0,1"],["1,0","1,1"]]}}"#)
                .unwrap();
        assert_eq!(encoder_count(&none), 0);
    }
}
