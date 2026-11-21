pub mod macros;
#[cfg(test)]
pub(crate) mod mock;

use std::io::Cursor;

use serde_json::Value;

use crate::keycode::{self, CodecError};
use crate::model::{Combo, KeyEntry, TapDance, TapDanceEdit};

const CMD_GET_PROTOCOL_VERSION: u8 = 0x01;
const CMD_GET_KEYBOARD_VALUE: u8 = 0x02;
const CMD_SET_KEYCODE: u8 = 0x05;
const CMD_BOOTLOADER_JUMP: u8 = 0x0B;
const CMD_MACRO_GET_COUNT: u8 = 0x0C;
const CMD_MACRO_GET_BUFFER_SIZE: u8 = 0x0D;
const CMD_MACRO_GET_BUFFER: u8 = 0x0E;
const CMD_MACRO_SET_BUFFER: u8 = 0x0F;
const CMD_GET_LAYER_COUNT: u8 = 0x11;
const CMD_KEYMAP_GET_BUFFER: u8 = 0x12;
const CMD_VIAL_PREFIX: u8 = 0xFE;

const VIAL_GET_KEYBOARD_ID: u8 = 0x00;
const VIAL_GET_SIZE: u8 = 0x01;
const VIAL_GET_DEFINITION: u8 = 0x02;
const VIAL_GET_ENCODER: u8 = 0x03;
const VIAL_SET_ENCODER: u8 = 0x04;
const VIAL_GET_UNLOCK_STATUS: u8 = 0x05;
const VIAL_UNLOCK_START: u8 = 0x06;
const VIAL_UNLOCK_POLL: u8 = 0x07;
const VIAL_DYNAMIC_ENTRY_OP: u8 = 0x0D;

const DYNAMIC_GET_COUNTS: u8 = 0x00;
const DYNAMIC_TAP_DANCE_GET: u8 = 0x01;
const DYNAMIC_TAP_DANCE_SET: u8 = 0x02;
const DYNAMIC_COMBO_GET: u8 = 0x03;
const DYNAMIC_COMBO_SET: u8 = 0x04;

const MATRIX_VALUE_ID: u8 = 0x03;
const PADLET_PROBE: [u8; 3] = [0x70, 0x50, 0x01];
const BUFFER_CHUNK: usize = 28;
const REPORT_LEN: usize = 32;
const MAX_BUFFER: usize = u16::MAX as usize + 1;
const MAX_DEFINITION_SIZE: u32 = 32 * 0xFFFF;

#[derive(Debug, thiserror::Error)]
pub enum VialError {
    #[error("transport error: {0}")]
    Transport(String),
    #[error("device did not handle command 0x{0:02X}")]
    Unhandled(u8),
    #[error("echo mismatch for command 0x{command:02X} at byte {index}: expected 0x{expected:02X}, got 0x{got:02X}")]
    Echo {
        command: u8,
        index: usize,
        expected: u8,
        got: u8,
    },
    #[error("device rejected entry {index} with status {status}")]
    EntryStatus { index: u8, status: u8 },
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("unable to decompress the keyboard definition")]
    Decompress,
    #[error("invalid keyboard definition: {0}")]
    Definition(String),
    #[error(transparent)]
    Codec(#[from] CodecError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub trait Transport {
    fn xfer(&mut self, req: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN], VialError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub size: u32,
    pub pages: u32,
    pub json: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicCounts {
    pub tap_dance: u8,
    pub combo: u8,
    pub key_override: u8,
    pub features: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlockStatus {
    pub unlocked: bool,
    pub in_progress: bool,
    pub keys: Vec<(u8, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlockPoll {
    pub unlocked: bool,
    pub in_progress: bool,
    pub counter: u8,
}

pub struct VialClient<T: Transport> {
    transport: T,
}

fn check_echo(resp: &[u8; REPORT_LEN], expected: &[u8]) -> Result<(), VialError> {
    for (index, want) in expected.iter().enumerate() {
        if resp[index] != *want {
            if index == 0 && resp[0] == 0xFF {
                return Err(VialError::Unhandled(*want));
            }
            return Err(VialError::Echo {
                command: expected[0],
                index,
                expected: *want,
                got: resp[index],
            });
        }
    }
    Ok(())
}

fn read_le_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_be_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}

fn bytes_per_matrix_row(cols: u8) -> usize {
    if cols > 24 {
        4
    } else if cols > 16 {
        3
    } else if cols > 8 {
        2
    } else {
        1
    }
}

fn decompress(payload: &[u8]) -> Result<Vec<u8>, VialError> {
    let mut output = Vec::new();
    if lzma_rs::xz_decompress(&mut Cursor::new(payload), &mut output).is_ok() {
        return Ok(output);
    }
    output.clear();
    lzma_rs::lzma_decompress(&mut Cursor::new(payload), &mut output)
        .map_err(|_| VialError::Decompress)?;
    Ok(output)
}

impl<T: Transport> VialClient<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }

    pub fn into_inner(self) -> T {
        self.transport
    }

    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    fn request(&mut self, bytes: &[u8]) -> Result<[u8; REPORT_LEN], VialError> {
        let mut req = [0u8; REPORT_LEN];
        req[..bytes.len()].copy_from_slice(bytes);
        self.transport.xfer(&req)
    }

    fn echo_request(&mut self, bytes: &[u8]) -> Result<[u8; REPORT_LEN], VialError> {
        let resp = self.request(bytes)?;
        check_echo(&resp, bytes)?;
        Ok(resp)
    }

    pub fn via_protocol(&mut self) -> Result<u16, VialError> {
        let resp = self.echo_request(&[CMD_GET_PROTOCOL_VERSION])?;
        Ok(read_be_u16(&resp, 1))
    }

    pub fn keyboard_id(&mut self) -> Result<(u32, [u8; 8]), VialError> {
        let resp = self.request(&[CMD_VIAL_PREFIX, VIAL_GET_KEYBOARD_ID])?;
        let protocol = u32::from_le_bytes([resp[0], resp[1], resp[2], resp[3]]);
        let mut uid = [0u8; 8];
        uid.copy_from_slice(&resp[4..12]);
        Ok((protocol, uid))
    }

    fn definition_size(&mut self) -> Result<u32, VialError> {
        let resp = self.request(&[CMD_VIAL_PREFIX, VIAL_GET_SIZE])?;
        let size = u32::from_le_bytes([resp[0], resp[1], resp[2], resp[3]]);
        if size == 0 || size > MAX_DEFINITION_SIZE {
            return Err(VialError::Protocol(format!(
                "implausible definition size {size}"
            )));
        }
        Ok(size)
    }

    pub fn definition(&mut self) -> Result<Definition, VialError> {
        let size = self.definition_size()?;
        let pages = size.div_ceil(REPORT_LEN as u32);
        let mut compressed = Vec::with_capacity(size as usize);
        for page in 0..pages {
            let page = page as u16;
            let resp = self.request(&[
                CMD_VIAL_PREFIX,
                VIAL_GET_DEFINITION,
                page as u8,
                (page >> 8) as u8,
            ])?;
            let remaining = size as usize - compressed.len();
            let take = remaining.min(REPORT_LEN);
            compressed.extend_from_slice(&resp[..take]);
        }
        let plain = decompress(&compressed)?;
        let json = serde_json::from_slice(&plain)
            .map_err(|error| VialError::Definition(error.to_string()))?;
        Ok(Definition { size, pages, json })
    }

    pub fn layer_count(&mut self) -> Result<u8, VialError> {
        let resp = self.echo_request(&[CMD_GET_LAYER_COUNT])?;
        Ok(resp[1])
    }

    pub fn read_keymap(
        &mut self,
        layers: u8,
        rows: u8,
        cols: u8,
    ) -> Result<Vec<Vec<Vec<KeyEntry>>>, VialError> {
        let total = layers as usize * rows as usize * cols as usize * 2;
        if total > MAX_BUFFER {
            return Err(VialError::Protocol(format!(
                "keymap is too large for 16-bit offsets ({total} bytes)"
            )));
        }
        let buffer = self.read_chunks(CMD_KEYMAP_GET_BUFFER, 0, total)?;
        let mut keymap = Vec::with_capacity(layers as usize);
        for layer in 0..layers {
            let mut layer_map = Vec::with_capacity(rows as usize);
            for row in 0..rows {
                let mut row_map = Vec::with_capacity(cols as usize);
                for col in 0..cols {
                    let offset = (layer as usize * rows as usize * cols as usize
                        + row as usize * cols as usize
                        + col as usize)
                        * 2;
                    row_map.push(keycode::entry(read_be_u16(&buffer, offset)));
                }
                layer_map.push(row_map);
            }
            keymap.push(layer_map);
        }
        Ok(keymap)
    }

    fn read_chunks(
        &mut self,
        command: u8,
        offset: usize,
        len: usize,
    ) -> Result<Vec<u8>, VialError> {
        let end = offset
            .checked_add(len)
            .filter(|end| *end <= MAX_BUFFER)
            .ok_or_else(|| {
                VialError::Protocol("buffer range does not fit 16-bit offsets".to_string())
            })?;
        let mut buffer = vec![0u8; len];
        let mut cursor = offset;
        while cursor < end {
            let size = (end - cursor).min(BUFFER_CHUNK);
            let req = [command, (cursor >> 8) as u8, cursor as u8, size as u8];
            let resp = self.echo_request(&req)?;
            buffer[cursor - offset..cursor - offset + size].copy_from_slice(&resp[4..4 + size]);
            cursor += size;
        }
        Ok(buffer)
    }

    pub fn set_keycode(
        &mut self,
        layer: u8,
        row: u8,
        col: u8,
        keycode: u16,
    ) -> Result<(), VialError> {
        let [high, low] = keycode.to_be_bytes();
        self.echo_request(&[CMD_SET_KEYCODE, layer, row, col, high, low])?;
        Ok(())
    }

    pub fn get_encoder(&mut self, layer: u8, index: u8) -> Result<[u16; 2], VialError> {
        let resp = self.request(&[CMD_VIAL_PREFIX, VIAL_GET_ENCODER, layer, index])?;
        Ok([read_be_u16(&resp, 0), read_be_u16(&resp, 2)])
    }

    pub fn set_encoder(
        &mut self,
        layer: u8,
        index: u8,
        direction: u8,
        keycode: u16,
    ) -> Result<(), VialError> {
        let [high, low] = keycode.to_be_bytes();
        self.echo_request(&[
            CMD_VIAL_PREFIX,
            VIAL_SET_ENCODER,
            layer,
            index,
            direction,
            high,
            low,
        ])?;
        Ok(())
    }

    pub fn macro_count(&mut self) -> Result<u8, VialError> {
        let resp = self.echo_request(&[CMD_MACRO_GET_COUNT])?;
        Ok(resp[1])
    }

    pub fn macro_buffer_size(&mut self) -> Result<u16, VialError> {
        let resp = self.echo_request(&[CMD_MACRO_GET_BUFFER_SIZE])?;
        Ok(read_be_u16(&resp, 1))
    }

    pub fn read_macro_buffer_range(
        &mut self,
        offset: usize,
        len: usize,
    ) -> Result<Vec<u8>, VialError> {
        self.read_chunks(CMD_MACRO_GET_BUFFER, offset, len)
    }

    pub fn read_macro_buffer(&mut self) -> Result<Vec<u8>, VialError> {
        let size = self.macro_buffer_size()?;
        self.read_macro_buffer_range(0, size as usize)
    }

    pub fn write_macro_buffer_range(
        &mut self,
        offset: usize,
        data: &[u8],
    ) -> Result<(), VialError> {
        if offset
            .checked_add(data.len())
            .is_none_or(|end| end > MAX_BUFFER)
        {
            return Err(VialError::Protocol(
                "macro data does not fit 16-bit offsets".to_string(),
            ));
        }
        for (index, chunk) in data.chunks(BUFFER_CHUNK).enumerate() {
            let cursor = offset + index * BUFFER_CHUNK;
            let mut req = [0u8; REPORT_LEN];
            req[0] = CMD_MACRO_SET_BUFFER;
            req[1] = (cursor >> 8) as u8;
            req[2] = cursor as u8;
            req[3] = chunk.len() as u8;
            req[4..4 + chunk.len()].copy_from_slice(chunk);
            let resp = self.transport.xfer(&req)?;
            check_echo(&resp, &req[..4])?;
        }
        Ok(())
    }

    pub fn write_macro_buffer(&mut self, data: &[u8]) -> Result<(), VialError> {
        let size = self.macro_buffer_size()? as usize;
        if data.len() > size {
            return Err(VialError::Codec(CodecError::BufferTooLarge {
                needed: data.len(),
                capacity: size,
            }));
        }
        self.write_macro_buffer_range(0, data)
    }

    pub fn dynamic_entry_counts(&mut self) -> Result<DynamicCounts, VialError> {
        let resp = self.request(&[CMD_VIAL_PREFIX, VIAL_DYNAMIC_ENTRY_OP, DYNAMIC_GET_COUNTS])?;
        Ok(DynamicCounts {
            tap_dance: resp[0],
            combo: resp[1],
            key_override: resp[2],
            features: resp[31],
        })
    }

    pub fn get_tap_dance(&mut self, index: u8) -> Result<TapDance, VialError> {
        let resp = self.request(&[
            CMD_VIAL_PREFIX,
            VIAL_DYNAMIC_ENTRY_OP,
            DYNAMIC_TAP_DANCE_GET,
            index,
        ])?;
        if resp[0] != 0 {
            return Err(VialError::EntryStatus {
                index,
                status: resp[0],
            });
        }
        let mut fields = [0u16; 5];
        for (slot, field) in fields.iter_mut().enumerate() {
            *field = read_le_u16(&resp, 1 + slot * 2);
        }
        Ok(TapDance {
            on_tap: keycode::entry(fields[0]),
            on_hold: keycode::entry(fields[1]),
            on_double_tap: keycode::entry(fields[2]),
            on_tap_hold: keycode::entry(fields[3]),
            tapping_term: fields[4],
        })
    }

    pub fn set_tap_dance(&mut self, index: u8, value: &TapDanceEdit) -> Result<(), VialError> {
        let mut req = vec![
            CMD_VIAL_PREFIX,
            VIAL_DYNAMIC_ENTRY_OP,
            DYNAMIC_TAP_DANCE_SET,
            index,
        ];
        for action in [
            &value.on_tap,
            &value.on_hold,
            &value.on_double_tap,
            &value.on_tap_hold,
        ] {
            req.extend_from_slice(&keycode::encode(action)?.to_le_bytes());
        }
        req.extend_from_slice(&value.tapping_term.to_le_bytes());
        let resp = self.request(&req)?;
        if resp[0] != 0 {
            return Err(VialError::EntryStatus {
                index,
                status: resp[0],
            });
        }
        Ok(())
    }

    pub fn get_combo(&mut self, index: u8) -> Result<Combo, VialError> {
        let resp = self.request(&[
            CMD_VIAL_PREFIX,
            VIAL_DYNAMIC_ENTRY_OP,
            DYNAMIC_COMBO_GET,
            index,
        ])?;
        if resp[0] != 0 {
            return Err(VialError::EntryStatus {
                index,
                status: resp[0],
            });
        }
        let keys = (0..4)
            .map(|slot| keycode::entry(read_le_u16(&resp, 1 + slot * 2)))
            .collect();
        let output = keycode::entry(read_le_u16(&resp, 9));
        Ok(Combo { keys, output })
    }

    pub fn set_combo(&mut self, index: u8, combo: &Combo) -> Result<(), VialError> {
        if combo.keys.len() != 4 {
            return Err(VialError::Protocol(format!(
                "combo {index} has {} keys, expected 4",
                combo.keys.len()
            )));
        }
        let mut req = vec![
            CMD_VIAL_PREFIX,
            VIAL_DYNAMIC_ENTRY_OP,
            DYNAMIC_COMBO_SET,
            index,
        ];
        for key in &combo.keys {
            req.extend_from_slice(&key.raw.to_le_bytes());
        }
        req.extend_from_slice(&combo.output.raw.to_le_bytes());
        let resp = self.request(&req)?;
        if resp[0] != 0 {
            return Err(VialError::EntryStatus {
                index,
                status: resp[0],
            });
        }
        Ok(())
    }

    pub fn unlock_status(&mut self) -> Result<UnlockStatus, VialError> {
        let resp = self.request(&[CMD_VIAL_PREFIX, VIAL_GET_UNLOCK_STATUS])?;
        let mut keys = Vec::new();
        for slot in 0..15 {
            let row = resp[2 + slot * 2];
            let col = resp[3 + slot * 2];
            if row != 0xFF && col != 0xFF {
                keys.push((row, col));
            }
        }
        Ok(UnlockStatus {
            unlocked: resp[0] != 0,
            in_progress: resp[1] != 0,
            keys,
        })
    }

    pub fn unlock_start(&mut self) -> Result<(), VialError> {
        self.echo_request(&[CMD_VIAL_PREFIX, VIAL_UNLOCK_START])?;
        Ok(())
    }

    pub fn unlock_poll(&mut self) -> Result<UnlockPoll, VialError> {
        let resp = self.request(&[CMD_VIAL_PREFIX, VIAL_UNLOCK_POLL])?;
        Ok(UnlockPoll {
            unlocked: resp[0] != 0,
            in_progress: resp[1] != 0,
            counter: resp[2],
        })
    }

    pub fn matrix_state(&mut self, rows: u8, cols: u8) -> Result<Vec<(u8, u8)>, VialError> {
        let width = bytes_per_matrix_row(cols);
        if cols > 32 || rows as usize * width + 2 > REPORT_LEN {
            return Err(VialError::Protocol(format!(
                "matrix {rows}x{cols} does not fit one report"
            )));
        }
        let req = [CMD_GET_KEYBOARD_VALUE, MATRIX_VALUE_ID];
        let resp = self.echo_request(&req)?;
        let mut pressed = Vec::new();
        for row in 0..rows {
            let mut mask = 0u32;
            for byte in 0..width {
                mask = (mask << 8) | u32::from(resp[2 + row as usize * width + byte]);
            }
            for col in 0..cols {
                if mask & (1u32 << col) != 0 {
                    pressed.push((row, col));
                }
            }
        }
        Ok(pressed)
    }

    pub fn padlet_layer_state(&mut self) -> Result<Option<(u32, u32)>, VialError> {
        let resp = self.request(&PADLET_PROBE)?;
        if resp[0] == 0xFF || resp[..3] != PADLET_PROBE[..] {
            return Ok(None);
        }
        let layer_state = u32::from_le_bytes([resp[4], resp[5], resp[6], resp[7]]);
        let default_layer_state = u32::from_le_bytes([resp[8], resp[9], resp[10], resp[11]]);
        Ok(Some((layer_state, default_layer_state)))
    }

    pub fn bootloader_jump(&mut self) -> Result<(), VialError> {
        match self.request(&[CMD_BOOTLOADER_JUMP]) {
            Ok(resp) => {
                if resp[0] == 0xFF {
                    Err(VialError::Unhandled(CMD_BOOTLOADER_JUMP))
                } else {
                    Ok(())
                }
            }
            Err(error) => {
                if matches!(&error, VialError::Transport(_) | VialError::Io(_)) {
                    Ok(())
                } else {
                    Err(error)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::MockDevice;
    use super::*;
    use crate::model::{Action, LayerOp, Mod, ModSet};

    fn read_request(bytes: &[u8; REPORT_LEN]) -> &[u8] {
        bytes
    }

    fn keycode_name(value: u16) -> String {
        keycode::name(value)
    }

    #[test]
    fn reads_keymap_in_chunks() {
        let mut client = VialClient::new(MockDevice::padlet());
        let keymap = client.read_keymap(10, 4, 4).unwrap();
        assert_eq!(keymap.len(), 10);
        assert_eq!(keymap[0].len(), 4);
        assert_eq!(keymap[0][0].len(), 4);
        assert_eq!(keymap[0][0][0].raw, 0x1806);
        assert_eq!(keymap[0][0][0].qmk, "RGUI(KC_C)");
        assert_eq!(keymap[0][0][1].raw, 0x0819);
        assert_eq!(keymap[0][0][2].raw, 0x0828);
        assert_eq!(keymap[0][0][3].action, Action::None);
        assert_eq!(keymap[0][1][0].raw, 0x7700);
        assert_eq!(keymap[0][1][0].action, Action::Macro { index: 0 });
        assert_eq!(keymap[1][0][0].raw, 0x02E3);
        assert_eq!(keymap[1][0][1].raw, 0x00E3);
        assert_eq!(keymap[1][3][3].raw, 0x5200);
        for layer in &keymap[2..] {
            for row in layer {
                for entry in row {
                    assert_eq!(entry.action, Action::Transparent);
                }
            }
        }

        let requests = &client.transport_mut().requests;
        assert_eq!(requests.len(), 12);
        for (chunk, request) in requests.iter().enumerate() {
            assert_eq!(request[0], CMD_KEYMAP_GET_BUFFER);
            let offset = (usize::from(request[1]) << 8) | usize::from(request[2]);
            assert_eq!(offset, chunk * BUFFER_CHUNK);
            let expected = 320 - offset;
            assert_eq!(usize::from(request[3]), expected.min(BUFFER_CHUNK));
        }
    }

    #[test]
    fn set_keycode_sends_exact_request() {
        let mut client = VialClient::new(MockDevice::padlet());
        client.set_keycode(2, 3, 1, 0x4105).unwrap();
        let requests = &client.transport_mut().requests;
        assert_eq!(requests.len(), 1);
        let mut expected = [0u8; REPORT_LEN];
        expected[..6].copy_from_slice(&[CMD_SET_KEYCODE, 2, 3, 1, 0x41, 0x05]);
        assert_eq!(&expected[..], read_request(&requests[0]));

        let keymap = client.read_keymap(10, 4, 4).unwrap();
        assert_eq!(keymap[2][3][1].raw, 0x4105);
        assert_eq!(keymap[2][3][1].qmk, "LT1(KC_B)");
    }

    #[test]
    fn tap_dance_response_vector() {
        let bytes = [
            0x00, 0x06, 0x08, 0x00, 0x00, 0x19, 0x08, 0x00, 0x00, 0x64, 0x00,
        ];
        let mut fields = [0u16; 5];
        for (slot, field) in fields.iter_mut().enumerate() {
            *field = u16::from_le_bytes([bytes[1 + slot * 2], bytes[2 + slot * 2]]);
        }
        let mut device = MockDevice::padlet();
        device.tap_dances[0] = fields;

        let mut client = VialClient::new(device);
        let dance = client.get_tap_dance(0).unwrap();
        assert_eq!(dance.on_tap.raw, 0x0806);
        assert_eq!(dance.on_tap.qmk, "LGUI(KC_C)");
        assert_eq!(dance.on_hold.raw, 0x0000);
        assert_eq!(dance.on_hold.qmk, "KC_NO");
        assert_eq!(dance.on_double_tap.qmk, "LGUI(KC_V)");
        assert_eq!(dance.on_tap_hold.qmk, "KC_NO");
        assert_eq!(dance.tapping_term, 100);

        let requests = &client.transport_mut().requests;
        assert_eq!(
            &requests[0][..4],
            &[
                CMD_VIAL_PREFIX,
                VIAL_DYNAMIC_ENTRY_OP,
                DYNAMIC_TAP_DANCE_GET,
                0
            ]
        );
    }

    #[test]
    fn tap_dance_set_round_trip() {
        let mut client = VialClient::new(MockDevice::padlet());
        let edit = TapDanceEdit {
            on_tap: Action::Shortcut {
                mods: ModSet {
                    mods: vec![Mod::Gui],
                    right: false,
                },
                code: "KC_C".to_string(),
            },
            on_hold: Action::None,
            on_double_tap: Action::Key {
                code: "KC_V".to_string(),
            },
            on_tap_hold: Action::Layer {
                op: LayerOp::Mo,
                layer: 1,
            },
            tapping_term: 175,
        };
        client.set_tap_dance(0, &edit).unwrap();
        let dance = client.get_tap_dance(0).unwrap();
        assert_eq!(dance.on_tap.raw, 0x0806);
        assert_eq!(dance.on_hold.raw, 0x0000);
        assert_eq!(dance.on_double_tap.raw, 0x0019);
        assert_eq!(dance.on_tap_hold.raw, 0x5221);
        assert_eq!(dance.tapping_term, 175);
    }

    #[test]
    fn encoder_and_combo_round_trip() {
        let mut client = VialClient::new(MockDevice::padlet());
        assert_eq!(client.get_encoder(1, 0).unwrap(), [0x00AA, 0x00A9]);
        client.set_encoder(1, 0, 1, 0x00AE).unwrap();
        assert_eq!(client.get_encoder(1, 0).unwrap(), [0x00AA, 0x00AE]);

        let combo = client.get_combo(0).unwrap();
        assert_eq!(combo.keys.len(), 4);
        assert_eq!(combo.keys[0].raw, 0x0004);
        assert_eq!(combo.output.raw, 0x0828);
        assert_eq!(combo.output.qmk, "LGUI(KC_ENTER)");
        client.set_combo(0, &combo).unwrap();
        assert_eq!(client.get_combo(0).unwrap(), combo);
    }

    #[test]
    fn definitions_are_decompressed() {
        let mut client = VialClient::new(MockDevice::padlet());
        let definition = client.definition().unwrap();
        assert_eq!(definition.json["matrix"]["rows"], 4);
        assert_eq!(definition.json["matrix"]["cols"], 4);
        assert_eq!(
            definition.size,
            definition.pages * REPORT_LEN as u32
                - (definition.pages * REPORT_LEN as u32 - definition.size)
        );
        assert!(definition.pages >= 1);
    }

    #[test]
    fn macro_buffer_round_trip() {
        let mut client = VialClient::new(MockDevice::padlet());
        assert_eq!(client.macro_count().unwrap(), 16);
        assert_eq!(client.macro_buffer_size().unwrap(), 347);
        let buffer = client.read_macro_buffer().unwrap();
        assert_eq!(buffer.len(), 347);
        assert_eq!(buffer[0..3], [0x01, 0x02, 0xE3]);
        let parsed = macros::parse(&buffer, 16);
        assert_eq!(parsed[0].len(), 6);

        let out = macros::try_serialize(&parsed).unwrap();
        client.write_macro_buffer(&out).unwrap();
        let read_back = client.read_macro_buffer().unwrap();
        assert_eq!(&read_back[..out.len()], &out[..]);

        let macro_requests: Vec<_> = client
            .transport_mut()
            .requests
            .iter()
            .filter(|request| {
                request[0] == CMD_MACRO_GET_BUFFER || request[0] == CMD_MACRO_SET_BUFFER
            })
            .collect();
        assert!(macro_requests
            .iter()
            .all(|request| usize::from(request[3]) <= BUFFER_CHUNK));
    }

    #[test]
    fn unlock_and_matrix() {
        let mut client = VialClient::new(MockDevice::padlet());
        let status = client.unlock_status().unwrap();
        assert!(!status.unlocked);
        assert!(!status.in_progress);
        assert_eq!(status.keys, vec![(0, 0), (3, 3)]);
        client.unlock_start().unwrap();
        let poll = client.unlock_poll().unwrap();
        assert!(!poll.unlocked);
        assert!(poll.in_progress);
        assert_eq!(poll.counter, 50);

        assert_eq!(
            client.matrix_state(4, 4).unwrap(),
            vec![(0, 0), (0, 2), (2, 3)]
        );
    }

    #[test]
    fn dynamic_counts_and_keyboard_id() {
        let mut client = VialClient::new(MockDevice::padlet());
        assert_eq!(client.via_protocol().unwrap(), 9);
        assert_eq!(client.layer_count().unwrap(), 10);
        let (protocol, uid) = client.keyboard_id().unwrap();
        assert_eq!(protocol, 6);
        assert_eq!(uid, [0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE]);
        let counts = client.dynamic_entry_counts().unwrap();
        assert_eq!(counts.tap_dance, 8);
        assert_eq!(counts.combo, 8);
        assert_eq!(counts.key_override, 0);
    }

    #[test]
    fn unhandled_commands_are_reported() {
        struct DeadTransport;
        impl Transport for DeadTransport {
            fn xfer(&mut self, _req: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN], VialError> {
                Ok([0xFF; REPORT_LEN])
            }
        }
        let mut client = VialClient::new(DeadTransport);
        assert!(matches!(
            client.via_protocol(),
            Err(VialError::Unhandled(0x01))
        ));
        assert!(matches!(
            client.layer_count(),
            Err(VialError::Unhandled(0x11))
        ));
    }

    #[test]
    fn firmware_unlock_counter_requires_200ms_polls() {
        let mut client = VialClient::new(MockDevice::padlet());
        client.unlock_start().unwrap();
        for _ in 0..500 {
            client.transport_mut().now_ms += 60;
            let poll = client.unlock_poll().unwrap();
            assert!(!poll.unlocked);
            assert!(poll.in_progress);
        }
        let requests = &client.transport_mut().requests;
        assert_eq!(&requests[0][..2], &[CMD_VIAL_PREFIX, VIAL_UNLOCK_START]);
        assert!(requests
            .iter()
            .skip(1)
            .all(|request| request[0] == CMD_VIAL_PREFIX && request[1] == VIAL_UNLOCK_POLL));

        let mut client = VialClient::new(MockDevice::padlet());
        client.unlock_start().unwrap();
        let mut polls = 0u16;
        loop {
            client.transport_mut().now_ms += 200;
            let poll = client.unlock_poll().unwrap();
            polls += 1;
            assert!(polls <= 50, "should unlock with 50 polls, got {polls}");
            if poll.unlocked {
                assert!(!poll.in_progress);
                assert_eq!(poll.counter, 0);
                assert_eq!(polls, 50);
                break;
            }
        }
    }

    #[test]
    fn padlet_firmware_probe_and_stock_fallback() {
        let mut stock = VialClient::new(MockDevice::padlet());
        assert_eq!(stock.padlet_layer_state().unwrap(), None);
        assert_eq!(&stock.transport_mut().requests[0][..3], &[0x70, 0x50, 0x01]);

        let mut device = MockDevice::padlet();
        device.padlet_layer = Some((0b1010, 0b0100));
        let mut client = VialClient::new(device);
        assert_eq!(client.padlet_layer_state().unwrap(), Some((0b1010, 0b0100)));
    }

    #[test]
    fn bootloader_jump_sends_command_and_survives_timeout() {
        let mut client = VialClient::new(MockDevice::padlet());
        client.bootloader_jump().unwrap();
        assert_eq!(client.transport_mut().requests[0][0], CMD_BOOTLOADER_JUMP);

        struct Silent;
        impl Transport for Silent {
            fn xfer(&mut self, _req: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN], VialError> {
                Err(VialError::Transport("device rebooted".to_string()))
            }
        }
        let mut silent = VialClient::new(Silent);
        assert!(silent.bootloader_jump().is_ok());
    }

    #[test]
    fn matrix_4x12_decodes_big_endian_rows() {
        let mut device = MockDevice::padlet();
        device.rows = 4;
        device.cols = 12;
        device.matrix_rows = vec![0x0801, 0, 0, 0];
        let mut client = VialClient::new(device);
        assert_eq!(client.matrix_state(4, 12).unwrap(), vec![(0, 0), (0, 11)]);
        let request = &client.transport_mut().requests[0];
        assert_eq!(&request[..2], &[CMD_GET_KEYBOARD_VALUE, MATRIX_VALUE_ID]);
    }

    #[test]
    fn matrix_columns_above_eight_use_two_bytes() {
        assert_eq!(bytes_per_matrix_row(4), 1);
        assert_eq!(bytes_per_matrix_row(8), 1);
        assert_eq!(bytes_per_matrix_row(9), 2);
        assert_eq!(bytes_per_matrix_row(16), 2);
        assert_eq!(bytes_per_matrix_row(17), 3);
        assert_eq!(bytes_per_matrix_row(24), 3);
        assert_eq!(bytes_per_matrix_row(25), 4);
        assert_eq!(keycode_name(0x0819), "LGUI(KC_V)");
    }
}
