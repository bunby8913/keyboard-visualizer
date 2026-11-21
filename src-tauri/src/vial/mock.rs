use super::{Transport, VialError, REPORT_LEN};

pub(crate) struct MockDevice {
    pub layers: u8,
    pub rows: u8,
    pub cols: u8,
    pub keymap: Vec<u16>,
    pub encoders: Vec<[u16; 2]>,
    pub encoder_count: u8,
    pub macro_count: u8,
    pub macro_buffer: Vec<u8>,
    pub tap_dances: Vec<[u16; 5]>,
    pub combos: Vec<[u16; 5]>,
    pub definition: Vec<u8>,
    pub uid: [u8; 8],
    pub vial_protocol: u32,
    pub via_protocol: u16,
    pub unlocked: bool,
    pub unlock_in_progress: bool,
    pub unlock_counter: u8,
    pub unlock_timer_ms: u64,
    pub now_ms: u64,
    pub unlock_keys: Vec<(u8, u8)>,
    pub matrix_rows: Vec<u16>,
    pub padlet_layer: Option<(u32, u32)>,
    pub requests: Vec<[u8; REPORT_LEN]>,
}

impl MockDevice {
    pub(crate) fn padlet() -> Self {
        let rows = 4usize;
        let cols = 4usize;
        let layers = 10usize;
        let mut keymap = vec![0u16; layers * rows * cols];
        keymap[0] = 0x1806;
        keymap[1] = 0x0819;
        keymap[2] = 0x0828;
        keymap[3] = 0x0000;
        keymap[4] = 0x7700;
        keymap[rows * cols] = 0x02E3;
        keymap[rows * cols + 1] = 0x00E3;
        keymap[rows * cols + 15] = 0x5200;
        for layer in 2..layers {
            for slot in 0..rows * cols {
                keymap[layer * rows * cols + slot] = 0x0001;
            }
        }

        let macro_prefix: [u8; 38] = [
            0x01, 0x02, 0xE3, 0x01, 0x02, 0xE2, 0x01, 0x02, 0x20, 0x01, 0x03, 0xE3, 0x01, 0x03,
            0xE2, 0x01, 0x03, 0x20, 0x00, 0x01, 0x02, 0xE1, 0x01, 0x02, 0xE3, 0x01, 0x02, 0x19,
            0x01, 0x03, 0xE1, 0x01, 0x03, 0xE3, 0x01, 0x03, 0x19, 0x00,
        ];
        let mut macro_buffer = vec![0u8; 347];
        macro_buffer[..macro_prefix.len()].copy_from_slice(&macro_prefix);

        let definition = br#"{"matrix": {"rows": 4, "cols": 4}, "layouts": {"keymap": [["0,0", "0,1", "0,2", "0,3", {"x": 0.25}, "0,0\n\n\n\n\n\n\n\n\ne", "0,1\n\n\n\n\n\n\n\n\ne"], ["1,0", "1,1", "1,2", "1,3"], ["2,0", "2,1", "2,2", "2,3"], ["3,0", "3,1", "3,2", "3,3"]]}}"#;
        let mut compressed = Vec::new();
        lzma_rs::xz_compress(&mut &definition[..], &mut compressed)
            .expect("compress mock definition");

        Self {
            layers: layers as u8,
            rows: rows as u8,
            cols: cols as u8,
            keymap,
            encoders: vec![[0x00AA, 0x00A9]; layers],
            encoder_count: 1,
            macro_count: 16,
            macro_buffer,
            tap_dances: (0..8)
                .map(|index| [0x0806, 0x0000, 0x0819, 0x0000, 200 + index as u16])
                .collect(),
            combos: (0..8)
                .map(|_| [0x0004, 0x0005, 0x0006, 0x0007, 0x0828])
                .collect(),
            definition: compressed,
            uid: [0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE],
            vial_protocol: 6,
            via_protocol: 9,
            unlocked: false,
            unlock_in_progress: false,
            unlock_counter: 50,
            unlock_timer_ms: 0,
            now_ms: 0,
            unlock_keys: vec![(0, 0), (3, 3)],
            matrix_rows: vec![0b0101, 0, 0b1000, 0],
            padlet_layer: None,
            requests: Vec::new(),
        }
    }

    fn keymap_index(&self, layer: u8, row: u8, col: u8) -> Option<usize> {
        if layer >= self.layers || row >= self.rows || col >= self.cols {
            return None;
        }
        Some(
            layer as usize * self.rows as usize * self.cols as usize
                + row as usize * self.cols as usize
                + col as usize,
        )
    }

    fn handle(&mut self, req: &[u8; REPORT_LEN]) -> [u8; REPORT_LEN] {
        let mut resp = *req;
        match req[0] {
            0x01 => {
                resp[1..3].copy_from_slice(&self.via_protocol.to_be_bytes());
            }
            0x02 => {
                resp[1] = 0x03;
                let width = if self.cols > 24 {
                    4
                } else if self.cols > 16 {
                    3
                } else if self.cols > 8 {
                    2
                } else {
                    1
                };
                for row in 0..self.rows as usize {
                    let value = self.matrix_rows.get(row).copied().unwrap_or(0) as u32;
                    for byte in 0..width {
                        resp[2 + row * width + byte] = (value >> (8 * (width - 1 - byte))) as u8;
                    }
                }
            }
            0x05 => {
                if let Some(index) = self.keymap_index(req[1], req[2], req[3]) {
                    self.keymap[index] = u16::from_be_bytes([req[4], req[5]]);
                }
            }
            0x0B => {}
            0x0C => resp[1] = self.macro_count,
            0x0D => resp[1..3].copy_from_slice(&(self.macro_buffer.len() as u16).to_be_bytes()),
            0x0E => {
                let offset = (usize::from(req[1]) << 8) | usize::from(req[2]);
                let size = usize::from(req[3]).min(28);
                let end = (offset + size).min(self.macro_buffer.len());
                if offset <= end {
                    resp[4..4 + end - offset].copy_from_slice(&self.macro_buffer[offset..end]);
                }
            }
            0x0F => {
                let offset = (usize::from(req[1]) << 8) | usize::from(req[2]);
                let size = usize::from(req[3]).min(28);
                let end = (offset + size).min(self.macro_buffer.len());
                if offset <= end {
                    self.macro_buffer[offset..end].copy_from_slice(&req[4..4 + end - offset]);
                }
            }
            0x11 => resp[1] = self.layers,
            0x12 => {
                let offset = (usize::from(req[1]) << 8) | usize::from(req[2]);
                let size = usize::from(req[3]).min(28);
                for index in 0..size {
                    let slot = offset / 2 + index / 2;
                    let value = self.keymap.get(slot).copied().unwrap_or(0);
                    let byte = (offset + index) % 2;
                    resp[4 + index] = if byte == 0 {
                        (value >> 8) as u8
                    } else {
                        value as u8
                    };
                }
            }
            0x70 => {
                resp = [0u8; REPORT_LEN];
                if req[1] == 0x50 && req[2] == 0x01 {
                    if let Some((layer_state, default_layer_state)) = self.padlet_layer {
                        resp[0] = 0x70;
                        resp[1] = 0x50;
                        resp[2] = 0x01;
                        resp[3] = 0x01;
                        resp[4..8].copy_from_slice(&layer_state.to_le_bytes());
                        resp[8..12].copy_from_slice(&default_layer_state.to_le_bytes());
                    } else {
                        resp[0] = 0xFF;
                    }
                } else {
                    resp[0] = 0xFF;
                }
            }
            0xFE => match req[1] {
                0x00 => {
                    resp = [0u8; REPORT_LEN];
                    resp[..4].copy_from_slice(&self.vial_protocol.to_le_bytes());
                    resp[4..12].copy_from_slice(&self.uid);
                }
                0x01 => resp[..4].copy_from_slice(&(self.definition.len() as u32).to_le_bytes()),
                0x02 => {
                    let page = usize::from(req[2]) | (usize::from(req[3]) << 8);
                    let start = page * REPORT_LEN;
                    resp = [0u8; REPORT_LEN];
                    if start < self.definition.len() {
                        let end = (start + REPORT_LEN).min(self.definition.len());
                        resp[..end - start].copy_from_slice(&self.definition[start..end]);
                    }
                }
                0x03 => {
                    let index = req[2] as usize * self.encoder_count as usize + req[3] as usize;
                    let entry = self.encoders.get(index).copied().unwrap_or([0, 0]);
                    resp[0..2].copy_from_slice(&entry[0].to_be_bytes());
                    resp[2..4].copy_from_slice(&entry[1].to_be_bytes());
                }
                0x04 => {
                    let index = req[2] as usize * self.encoder_count as usize + req[3] as usize;
                    if let Some(entry) = self.encoders.get_mut(index) {
                        entry[req[4] as usize & 1] = u16::from_be_bytes([req[5], req[6]]);
                    }
                }
                0x05 => {
                    resp = [0xFF; REPORT_LEN];
                    resp[0] = self.unlocked as u8;
                    resp[1] = self.unlock_in_progress as u8;
                    for (slot, (row, col)) in self.unlock_keys.iter().enumerate() {
                        resp[2 + slot * 2] = *row;
                        resp[3 + slot * 2] = *col;
                    }
                }
                0x06 => {
                    self.unlock_in_progress = true;
                    self.unlock_counter = 50;
                    self.unlock_timer_ms = self.now_ms;
                }
                0x07 => {
                    if self.unlock_in_progress {
                        if self.now_ms.saturating_sub(self.unlock_timer_ms) > 100 {
                            self.unlock_timer_ms = self.now_ms;
                            self.unlock_counter = self.unlock_counter.saturating_sub(1);
                            if self.unlock_counter == 0 {
                                self.unlock_in_progress = false;
                                self.unlocked = true;
                            }
                        } else {
                            self.unlock_counter = 50;
                        }
                    }
                    resp[0] = self.unlocked as u8;
                    resp[1] = self.unlock_in_progress as u8;
                    resp[2] = self.unlock_counter;
                }
                0x0D => match req[2] {
                    0x00 => {
                        resp = [0u8; REPORT_LEN];
                        resp[0] = self.tap_dances.len() as u8;
                        resp[1] = self.combos.len() as u8;
                        resp[2] = 0;
                    }
                    0x01 => {
                        let index = req[3] as usize;
                        resp = [0u8; REPORT_LEN];
                        if let Some(entry) = self.tap_dances.get(index) {
                            for (slot, value) in entry.iter().enumerate() {
                                resp[1 + slot * 2..3 + slot * 2]
                                    .copy_from_slice(&value.to_le_bytes());
                            }
                        } else {
                            resp[0] = 1;
                        }
                    }
                    0x02 => {
                        let index = req[3] as usize;
                        resp = [0u8; REPORT_LEN];
                        if let Some(entry) = self.tap_dances.get_mut(index) {
                            for slot in 0..5 {
                                entry[slot] =
                                    u16::from_le_bytes([req[4 + slot * 2], req[5 + slot * 2]]);
                            }
                        } else {
                            resp[0] = 1;
                        }
                    }
                    0x03 => {
                        let index = req[3] as usize;
                        resp = [0u8; REPORT_LEN];
                        if let Some(entry) = self.combos.get(index) {
                            for (slot, value) in entry.iter().enumerate() {
                                resp[1 + slot * 2..3 + slot * 2]
                                    .copy_from_slice(&value.to_le_bytes());
                            }
                        } else {
                            resp[0] = 1;
                        }
                    }
                    0x04 => {
                        let index = req[3] as usize;
                        resp = [0u8; REPORT_LEN];
                        if let Some(entry) = self.combos.get_mut(index) {
                            for slot in 0..5 {
                                entry[slot] =
                                    u16::from_le_bytes([req[4 + slot * 2], req[5 + slot * 2]]);
                            }
                        } else {
                            resp[0] = 1;
                        }
                    }
                    _ => {}
                },
                _ => {}
            },
            _ => resp[0] = 0xFF,
        }
        resp
    }
}

impl Transport for MockDevice {
    fn xfer(&mut self, req: &[u8; REPORT_LEN]) -> Result<[u8; REPORT_LEN], VialError> {
        self.requests.push(*req);
        Ok(self.handle(req))
    }
}
