use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::model::{Action, KeyEntry, LayerOp, LayerSource, LayerState};

const DEFAULT_TAPPING_TERM: Duration = Duration::from_millis(200);
const TT_TAPS: u8 = 5;

#[derive(Debug, Clone)]
struct Held {
    action: Action,
    pressed: Instant,
    osl: bool,
    other_pressed: bool,
    activated: bool,
    oneshot_layer: Option<u8>,
}

pub fn firmware_state(layer_mask: u32, default_layer_mask: u32) -> LayerState {
    let combined = layer_mask | default_layer_mask;
    LayerState {
        active: if combined == 0 {
            0
        } else {
            (31 - combined.leading_zeros()) as u8
        },
        layer_mask,
        default_layer: if default_layer_mask == 0 {
            0
        } else {
            default_layer_mask.trailing_zeros() as u8
        },
        source: LayerSource::Firmware,
    }
}

#[derive(Debug, Clone)]
pub struct LayerEngine {
    layer_mask: u32,
    default_layer: u8,
    held: HashMap<(u8, u8), Held>,
    oneshot: Option<u8>,
    tt_taps: u8,
    tapping_term: Duration,
}

impl Default for LayerEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LayerEngine {
    pub fn new() -> Self {
        Self::with_tapping_term(DEFAULT_TAPPING_TERM)
    }

    pub fn with_tapping_term(tapping_term: Duration) -> Self {
        Self {
            layer_mask: 0,
            default_layer: 0,
            held: HashMap::new(),
            oneshot: None,
            tt_taps: 0,
            tapping_term,
        }
    }

    fn active_mask(&self) -> u32 {
        self.layer_mask | (1u32 << self.default_layer.min(31))
    }

    fn set(&mut self, layer: u8) {
        self.layer_mask |= 1u32 << layer.min(31);
    }

    fn clear(&mut self, layer: u8) {
        self.layer_mask &= !(1u32 << layer.min(31));
    }

    fn toggle(&mut self, layer: u8) {
        self.layer_mask ^= 1u32 << layer.min(31);
    }

    fn resolve(&self, keymap: &[Vec<Vec<KeyEntry>>], row: u8, col: u8) -> Action {
        let mut mask = self.active_mask();
        while mask != 0 {
            let layer = 31 - mask.leading_zeros() as usize;
            mask &= !(1u32 << layer);
            let entry = keymap
                .get(layer)
                .and_then(|layer_map| layer_map.get(row as usize))
                .and_then(|columns| columns.get(col as usize));
            if let Some(entry) = entry {
                if !matches!(entry.action, Action::Transparent) {
                    return entry.action.clone();
                }
            }
        }
        Action::Transparent
    }

    pub fn press(&mut self, row: u8, col: u8, now: Instant, keymap: &[Vec<Vec<KeyEntry>>]) {
        if self.held.contains_key(&(row, col)) {
            return;
        }
        for ((held_row, held_col), held) in self.held.iter_mut() {
            if held.osl && (*held_row, *held_col) != (row, col) {
                held.other_pressed = true;
            }
        }
        let oneshot_layer = self.oneshot.take();
        let action = self.resolve(keymap, row, col);
        let (osl, layer_op) = match &action {
            Action::Layer { op, layer } => {
                if matches!(op, LayerOp::Osl) {
                    self.set(*layer);
                }
                (*op == LayerOp::Osl, Some((*op, *layer)))
            }
            _ => (false, None),
        };
        match layer_op {
            Some((LayerOp::Mo, layer)) | Some((LayerOp::Tt, layer)) => {
                self.set(layer);
            }
            Some((LayerOp::Tg, layer)) => {
                self.toggle(layer);
            }
            Some((LayerOp::To, layer)) => {
                self.layer_mask = 1u32 << layer.min(31);
            }
            Some((LayerOp::Df, layer)) => {
                self.default_layer = layer;
            }
            _ => {}
        }
        if let Action::LayerMod { layer, .. } = &action {
            self.set(*layer);
        }
        self.held.insert(
            (row, col),
            Held {
                action,
                pressed: now,
                osl,
                other_pressed: false,
                activated: false,
                oneshot_layer,
            },
        );
    }

    pub fn release(&mut self, row: u8, col: u8, now: Instant) {
        let Some(held) = self.held.remove(&(row, col)) else {
            return;
        };
        if let Some(layer) = held.oneshot_layer {
            self.clear(layer);
        }
        match held.action {
            Action::Layer { op, layer } => match op {
                LayerOp::Mo => self.clear(layer),
                LayerOp::Osl => {
                    if held.other_pressed {
                        self.clear(layer);
                    } else {
                        self.oneshot = Some(layer);
                    }
                }
                LayerOp::Tt => {
                    self.clear(layer);
                    if now.saturating_duration_since(held.pressed) < self.tapping_term {
                        self.tt_taps = self.tt_taps.saturating_add(1);
                        if self.tt_taps >= TT_TAPS {
                            self.tt_taps = 0;
                            self.toggle(layer);
                        }
                    } else {
                        self.tt_taps = 0;
                    }
                }
                LayerOp::Tg | LayerOp::To | LayerOp::Df => {}
            },
            Action::LayerMod { layer, .. } => self.clear(layer),
            Action::LayerTap { layer, .. } => {
                if held.activated {
                    self.clear(layer);
                }
            }
            _ => {}
        }
    }

    pub fn tick(&mut self, now: Instant) {
        let mut activate = Vec::new();
        for ((row, col), held) in self.held.iter() {
            if held.activated {
                continue;
            }
            if let Action::LayerTap { layer, .. } = held.action {
                if now.saturating_duration_since(held.pressed) >= self.tapping_term {
                    activate.push(((*row, *col), layer));
                }
            }
        }
        for (key, layer) in activate {
            self.set(layer);
            if let Some(held) = self.held.get_mut(&key) {
                held.activated = true;
            }
        }
    }

    pub fn reset(&mut self) {
        self.layer_mask = 0;
        self.held.clear();
        self.oneshot = None;
        self.tt_taps = 0;
    }

    pub fn state(&self) -> LayerState {
        let mask = self.active_mask();
        let active = if mask == 0 {
            0
        } else {
            (31 - mask.leading_zeros()) as u8
        };
        LayerState {
            active,
            layer_mask: self.layer_mask,
            default_layer: self.default_layer,
            source: LayerSource::Simulated,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keycode::{decode, entry};

    fn blank() -> Vec<Vec<Vec<KeyEntry>>> {
        vec![vec![vec![entry(0x0001); 4]; 4]; 10]
    }

    fn with_layer(
        keymap: &mut [Vec<Vec<KeyEntry>>],
        layer: usize,
        row: usize,
        col: usize,
        raw: u16,
    ) {
        keymap[layer][row][col] = entry(raw);
    }

    fn engine() -> (LayerEngine, Vec<Vec<Vec<KeyEntry>>>, Instant) {
        (LayerEngine::new(), blank(), Instant::now())
    }

    #[test]
    fn mo_holds_layer_while_pressed() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5221);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().active, 1);
        engine.release(0, 0, now + Duration::from_millis(10));
        assert_eq!(engine.state().active, 0);
    }

    #[test]
    fn layer_mod_holds_layer() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5022);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().layer_mask, 1 << 1);
        engine.release(0, 0, now + Duration::from_millis(10));
        assert_eq!(engine.state().layer_mask, 0);
    }

    #[test]
    fn tg_toggles_on_press() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5262);
        engine.press(0, 0, now, &keymap);
        engine.release(0, 0, now);
        assert_eq!(engine.state().layer_mask, 1 << 2);
        engine.press(0, 0, now, &keymap);
        engine.release(0, 0, now);
        assert_eq!(engine.state().layer_mask, 0);
    }

    #[test]
    fn to_replaces_mask_and_df_changes_default() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5203);
        with_layer(&mut keymap, 0, 0, 1, 0x5244);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().layer_mask, 1 << 3);
        assert_eq!(engine.state().active, 3);
        engine.press(0, 1, now, &keymap);
        assert_eq!(engine.state().default_layer, 4);
        assert_eq!(engine.state().active, 4);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().layer_mask, 1 << 3);
    }

    #[test]
    fn osl_released_alone_arms_one_shot() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5281);
        with_layer(&mut keymap, 1, 1, 1, 0x0004);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().active, 1);
        engine.release(0, 0, now + Duration::from_millis(20));
        assert_eq!(engine.state().active, 1);
        engine.press(1, 1, now + Duration::from_millis(40), &keymap);
        assert_eq!(engine.resolve(&keymap, 1, 1), decode(0x0004));
        engine.release(1, 1, now + Duration::from_millis(60));
        assert_eq!(engine.state().active, 0);
        assert_eq!(engine.state().layer_mask, 0);
    }

    #[test]
    fn osl_with_other_key_clears_on_release() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5281);
        engine.press(0, 0, now, &keymap);
        engine.press(2, 2, now + Duration::from_millis(10), &keymap);
        engine.release(0, 0, now + Duration::from_millis(20));
        assert_eq!(engine.state().layer_mask, 0);
        engine.release(2, 2, now + Duration::from_millis(30));
        assert_eq!(engine.state().active, 0);
    }

    #[test]
    fn lt_activates_after_tapping_term_only() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x4105);
        engine.press(0, 0, now, &keymap);
        engine.tick(now + Duration::from_millis(100));
        assert_eq!(engine.state().layer_mask, 0);
        engine.tick(now + Duration::from_millis(210));
        assert_eq!(engine.state().layer_mask, 1 << 1);
        engine.release(0, 0, now + Duration::from_millis(300));
        assert_eq!(engine.state().layer_mask, 0);
    }

    #[test]
    fn lt_quick_release_does_not_change_layer() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x4105);
        engine.press(0, 0, now, &keymap);
        engine.release(0, 0, now + Duration::from_millis(50));
        assert_eq!(engine.state().layer_mask, 0);
    }

    #[test]
    fn transparent_falls_through_to_default_layer() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x0004);
        with_layer(&mut keymap, 0, 0, 1, 0x5221);
        engine.press(0, 1, now, &keymap);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().active, 1);
        assert_eq!(engine.resolve(&keymap, 0, 0), decode(0x0004));
        engine.release(0, 0, now);
        assert_eq!(engine.state().active, 1);
    }

    #[test]
    fn release_uses_action_resolved_at_press() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5221);
        with_layer(&mut keymap, 1, 1, 1, 0x5200);
        engine.press(0, 0, now, &keymap);
        engine.press(1, 1, now, &keymap);
        assert_eq!(engine.state().layer_mask, 1 << 0);
        engine.release(1, 1, now);
        assert_eq!(engine.state().layer_mask, 1 << 0);
        engine.release(0, 0, now);
        assert_eq!(engine.state().layer_mask, 1 << 0);
    }

    #[test]
    fn real_fixture_l1_to_zero() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5221);
        with_layer(&mut keymap, 1, 3, 3, 0x5200);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().active, 1);
        engine.press(3, 3, now + Duration::from_millis(5), &keymap);
        assert_eq!(engine.state().active, 0);
        assert_eq!(engine.state().layer_mask, 1);
        engine.release(3, 3, now + Duration::from_millis(10));
        engine.release(0, 0, now + Duration::from_millis(15));
        assert_eq!(engine.state().layer_mask, 1 << 0);
        assert_eq!(engine.state().active, 0);
    }

    #[test]
    fn tt_momentary_and_five_quick_taps_toggle() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x52C2);
        engine.press(0, 0, now, &keymap);
        assert_eq!(engine.state().layer_mask, 1 << 2);
        engine.release(0, 0, now + Duration::from_millis(50));
        assert_eq!(engine.state().layer_mask, 0);
        for tap in 0..4u64 {
            let start = now + Duration::from_millis(100 + tap * 100);
            engine.press(0, 0, start, &keymap);
            engine.release(0, 0, start + Duration::from_millis(50));
        }
        assert_eq!(engine.state().layer_mask, 1 << 2);

        engine.press(0, 0, now + Duration::from_millis(700), &keymap);
        engine.release(0, 0, now + Duration::from_millis(750));
        assert_eq!(engine.state().layer_mask, 0);
    }

    #[test]
    fn firmware_state_uses_firmware_layers() {
        let state = firmware_state(0b1000, 0b0001);
        assert_eq!(state.active, 3);
        assert_eq!(state.layer_mask, 0b1000);
        assert_eq!(state.default_layer, 0);
        assert_eq!(state.source, LayerSource::Firmware);

        let default_only = firmware_state(0, 0b0100);
        assert_eq!(default_only.active, 2);
        assert_eq!(default_only.default_layer, 2);
        assert_eq!(default_only.layer_mask, 0);

        let empty = firmware_state(0, 0);
        assert_eq!(empty.active, 0);
        assert_eq!(empty.default_layer, 0);
    }

    #[test]
    fn reset_clears_state() {
        let (mut engine, mut keymap, now) = engine();
        with_layer(&mut keymap, 0, 0, 0, 0x5221);
        engine.press(0, 0, now, &keymap);
        engine.reset();
        assert_eq!(engine.state().layer_mask, 0);
        assert_eq!(engine.state().active, 0);
    }
}
