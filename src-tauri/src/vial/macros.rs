use crate::keycode::{self, CodecError};
use crate::model::MacroStep;

pub const SS_QMK_PREFIX: u8 = 1;
pub const SS_TAP_CODE: u8 = 1;
pub const SS_DOWN_CODE: u8 = 2;
pub const SS_UP_CODE: u8 = 3;
pub const SS_DELAY_CODE: u8 = 4;
pub const VIAL_MACRO_EXT_TAP: u8 = 5;
pub const VIAL_MACRO_EXT_DOWN: u8 = 6;
pub const VIAL_MACRO_EXT_UP: u8 = 7;

pub const MAX_DELAY_MS: u32 = 65024;

fn push_keycode(steps: &mut Vec<MacroStep>, op: u8, code: u16) {
    match op {
        SS_TAP_CODE => steps.push(MacroStep::Tap {
            code: keycode::name(code),
        }),
        SS_DOWN_CODE => steps.push(MacroStep::Down {
            code: keycode::name(code),
        }),
        SS_UP_CODE => steps.push(MacroStep::Up {
            code: keycode::name(code),
        }),
        _ => {}
    }
}

fn parse_one(data: &[u8]) -> Vec<MacroStep> {
    let mut steps = Vec::new();
    let mut text = Vec::new();
    let mut index = 0;
    while index < data.len() {
        if data[index] != SS_QMK_PREFIX {
            text.push(data[index]);
            index += 1;
            continue;
        }
        if !text.is_empty() {
            steps.push(MacroStep::Text {
                text: String::from_utf8_lossy(&text).into_owned(),
            });
            text.clear();
        }
        if index + 1 >= data.len() {
            break;
        }
        let op = data[index + 1];
        match op {
            SS_TAP_CODE | SS_DOWN_CODE | SS_UP_CODE => {
                if index + 2 >= data.len() {
                    break;
                }
                push_keycode(&mut steps, op, u16::from(data[index + 2]));
                index += 3;
            }
            VIAL_MACRO_EXT_TAP | VIAL_MACRO_EXT_DOWN | VIAL_MACRO_EXT_UP => {
                if index + 3 >= data.len() {
                    break;
                }
                let mut code = u16::from_le_bytes([data[index + 2], data[index + 3]]);
                if code > 0xFF00 {
                    code = (code & 0x00FF) << 8;
                }
                let basic = match op {
                    VIAL_MACRO_EXT_DOWN => SS_DOWN_CODE,
                    VIAL_MACRO_EXT_UP => SS_UP_CODE,
                    _ => SS_TAP_CODE,
                };
                push_keycode(&mut steps, basic, code);
                index += 4;
            }
            SS_DELAY_CODE => {
                if index + 3 >= data.len() {
                    break;
                }
                let low = u32::from(data[index + 2].saturating_sub(1));
                let high = u32::from(data[index + 3].saturating_sub(1));
                steps.push(MacroStep::Delay {
                    ms: low + high * 255,
                });
                index += 4;
            }
            _ => index += 2,
        }
    }
    if !text.is_empty() {
        steps.push(MacroStep::Text {
            text: String::from_utf8_lossy(&text).into_owned(),
        });
    }
    steps
}

pub fn parse(buffer: &[u8], count: usize) -> Vec<Vec<MacroStep>> {
    let mut macros = Vec::with_capacity(count);
    let mut segments = buffer.split(|byte| *byte == 0);
    for _ in 0..count {
        macros.push(parse_one(segments.next().unwrap_or(&[])));
    }
    macros
}

fn write_key(
    steps: &mut Vec<u8>,
    code: &str,
    basic_op: u8,
    ext_op: u8,
    strict: bool,
) -> Result<(), CodecError> {
    let value = match keycode::parse_name(code) {
        Ok(value) => value,
        Err(error) => {
            if strict {
                return Err(error);
            }
            0
        }
    };
    steps.push(SS_QMK_PREFIX);
    if value < 0x0100 {
        steps.push(basic_op);
        steps.push(value as u8);
    } else {
        steps.push(ext_op);
        let encoded = if value % 0x0100 == 0 {
            0xFF00 | (value >> 8)
        } else {
            value
        };
        steps.extend_from_slice(&encoded.to_le_bytes());
    }
    Ok(())
}

fn write_one(steps: &[MacroStep], out: &mut Vec<u8>, strict: bool) -> Result<(), CodecError> {
    for step in steps {
        match step {
            MacroStep::Text { text } => out.extend_from_slice(text.as_bytes()),
            MacroStep::Tap { code } => {
                write_key(out, code, SS_TAP_CODE, VIAL_MACRO_EXT_TAP, strict)?
            }
            MacroStep::Down { code } => {
                write_key(out, code, SS_DOWN_CODE, VIAL_MACRO_EXT_DOWN, strict)?
            }
            MacroStep::Up { code } => write_key(out, code, SS_UP_CODE, VIAL_MACRO_EXT_UP, strict)?,
            MacroStep::Delay { ms } => {
                let delay = if *ms > MAX_DELAY_MS {
                    if strict {
                        return Err(CodecError::DelayTooLarge(*ms));
                    }
                    MAX_DELAY_MS
                } else {
                    *ms
                };
                out.push(SS_QMK_PREFIX);
                out.push(SS_DELAY_CODE);
                out.push(((delay % 255) + 1) as u8);
                out.push((delay / 255 + 1) as u8);
            }
        }
    }
    out.push(0);
    Ok(())
}

pub fn try_serialize(macros: &[Vec<MacroStep>]) -> Result<Vec<u8>, CodecError> {
    let mut out = Vec::new();
    for steps in macros {
        write_one(steps, &mut out, true)?;
    }
    Ok(out)
}

pub fn serialize(macros: &[Vec<MacroStep>]) -> Vec<u8> {
    let mut out = Vec::new();
    for steps in macros {
        write_one(steps, &mut out, false).expect("lenient macro serialization cannot fail");
    }
    out
}

pub fn serialized_len(macros: &[Vec<MacroStep>]) -> usize {
    serialize(macros).len()
}

pub fn check_capacity(macros: &[Vec<MacroStep>], buffer_size: usize) -> Result<usize, CodecError> {
    let data = try_serialize(macros)?;
    if data.len() > buffer_size {
        return Err(CodecError::BufferTooLarge {
            needed: data.len(),
            capacity: buffer_size,
        });
    }
    Ok(data.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(step: &MacroStep) -> &str {
        match step {
            MacroStep::Tap { code } | MacroStep::Down { code } | MacroStep::Up { code } => code,
            _ => panic!("not a keycode step"),
        }
    }

    fn device_buffer() -> Vec<u8> {
        let prefix: [u8; 38] = [
            0x01, 0x02, 0xE3, 0x01, 0x02, 0xE2, 0x01, 0x02, 0x20, 0x01, 0x03, 0xE3, 0x01, 0x03,
            0xE2, 0x01, 0x03, 0x20, 0x00, 0x01, 0x02, 0xE1, 0x01, 0x02, 0xE3, 0x01, 0x02, 0x19,
            0x01, 0x03, 0xE1, 0x01, 0x03, 0xE3, 0x01, 0x03, 0x19, 0x00,
        ];
        let mut buffer = vec![0u8; 347];
        buffer[..prefix.len()].copy_from_slice(&prefix);
        buffer
    }

    #[test]
    fn parses_captured_device_buffer() {
        let macros = parse(&device_buffer(), 16);
        assert_eq!(macros.len(), 16);
        assert_eq!(macros[0].len(), 6);
        assert!(matches!(macros[0][0], MacroStep::Down { .. }));
        assert_eq!(code(&macros[0][0]), "KC_LGUI");
        assert_eq!(code(&macros[0][1]), "KC_LALT");
        assert_eq!(code(&macros[0][2]), "KC_3");
        assert!(matches!(macros[0][3], MacroStep::Up { .. }));
        assert_eq!(code(&macros[0][5]), "KC_3");
        assert_eq!(code(&macros[1][0]), "KC_LSHIFT");
        assert_eq!(code(&macros[1][2]), "KC_V");
        assert_eq!(code(&macros[1][5]), "KC_V");
        for macro_steps in &macros[2..] {
            assert!(macro_steps.is_empty());
        }
    }

    #[test]
    fn serializes_captured_device_buffer_exactly() {
        let buffer = device_buffer();
        let macros = parse(&buffer, 16);
        let out = serialize(&macros);
        assert_eq!(out.len(), 52);
        assert_eq!(&out[..38], &buffer[..38]);
        assert!(out[38..].iter().all(|byte| *byte == 0));
        assert_eq!(try_serialize(&macros).unwrap(), out);
    }

    #[test]
    fn text_and_delay_round_trip() {
        let macros = vec![vec![
            MacroStep::Text {
                text: "hello, world!".to_string(),
            },
            MacroStep::Delay { ms: 1000 },
            MacroStep::Text {
                text: "héllo".to_string(),
            },
        ]];
        let bytes = serialize(&macros);
        assert_eq!(
            bytes,
            vec![
                b'h', b'e', b'l', b'l', b'o', b',', b' ', b'w', b'o', b'r', b'l', b'd', b'!', 0x01,
                0x04, 236, 4, 0x68, 0xC3, 0xA9, b'l', b'l', b'o', 0x00,
            ]
        );
        assert_eq!(parse(&bytes, 1), macros);
    }

    #[test]
    fn extended_keycodes_round_trip() {
        let macros = vec![vec![
            MacroStep::Tap {
                code: "QK_BOOT".to_string(),
            },
            MacroStep::Down {
                code: "LGUI(KC_C)".to_string(),
            },
            MacroStep::Up {
                code: "MO(0)".to_string(),
            },
        ]];
        let bytes = serialize(&macros);
        assert_eq!(bytes[..4], [0x01, 0x05, 0x7C, 0xFF]);
        assert_eq!(bytes[4], 0x01);
        assert_eq!(bytes[5], 0x06);
        assert_eq!(bytes[6..8], [0x06, 0x08]);
        assert_eq!(&bytes[8..13], &[0x01, 0x07, 0x20, 0x52, 0x00]);
        assert_eq!(parse(&bytes, 1), macros);
    }

    #[test]
    fn delay_bounds() {
        let macro_steps = vec![MacroStep::Delay { ms: MAX_DELAY_MS }];
        let bytes = serialize(std::slice::from_ref(&macro_steps));
        assert_eq!(&bytes[..4], &[0x01, 0x04, 0xFF, 0xFF]);
        assert_eq!(parse(&bytes, 1), vec![macro_steps]);
        assert_eq!(
            try_serialize(&[vec![MacroStep::Delay {
                ms: MAX_DELAY_MS + 1
            }]]),
            Err(CodecError::DelayTooLarge(MAX_DELAY_MS + 1))
        );
    }

    #[test]
    fn capacity_check_and_strict_errors() {
        let macros = parse(&device_buffer(), 16);
        assert_eq!(check_capacity(&macros, 347).unwrap(), 52);
        assert_eq!(
            check_capacity(&macros, 10),
            Err(CodecError::BufferTooLarge {
                needed: 52,
                capacity: 10
            })
        );
        assert_eq!(
            try_serialize(&[vec![MacroStep::Tap {
                code: "NOPE".to_string()
            }]]),
            Err(CodecError::UnknownName("NOPE".to_string()))
        );
        assert_eq!(
            serialize(&[vec![MacroStep::Tap {
                code: "NOPE".to_string()
            }]]),
            vec![0x01, 0x01, 0x00, 0x00]
        );
    }

    #[test]
    fn count_pads_and_truncates() {
        let buffer = device_buffer();
        let macros = parse(&buffer, 3);
        assert_eq!(macros.len(), 3);
        assert_eq!(macros[2].len(), 0);
        let more = parse(&buffer, 20);
        assert_eq!(more.len(), 20);
        assert!(more[19].is_empty());
    }
}
