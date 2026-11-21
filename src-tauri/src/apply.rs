use std::path::{Path, PathBuf};

use crate::device::{is_transport_error, refresh_snapshot};
use crate::keycode::{self, CodecError};
use crate::model::{ApplyProgress, ApplyReport, Change, Combo, MacroStep, Snapshot, TapDanceEdit};
use crate::vial::{macros, Transport, VialClient};
use crate::vil::{self, VilData, VilExtras};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanOp {
    Key {
        layer: u8,
        row: u8,
        col: u8,
        raw: u16,
    },
    Encoder {
        layer: u8,
        index: u8,
        ccw: u16,
        cw: u16,
    },
    Macro {
        macros: Vec<Vec<MacroStep>>,
        data: Vec<u8>,
    },
    TapDance {
        index: u8,
        value: TapDanceEdit,
        raws: [u16; 4],
    },
    Combo {
        index: u8,
        combo: Combo,
    },
}

impl PlanOp {
    fn label(&self) -> String {
        match self {
            Self::Key {
                layer, row, col, ..
            } => format!("L{layer} R{row} C{col}"),
            Self::Encoder { layer, index, .. } => format!("L{layer} encoder {index}"),
            Self::Macro { .. } => "Macros".to_string(),
            Self::TapDance { index, .. } => format!("Tap dance {index}"),
            Self::Combo { index, .. } => format!("Combo {index}"),
        }
    }
}

fn tap_dance_op(index: u8, value: &TapDanceEdit, errors: &mut Vec<String>) -> Option<PlanOp> {
    let actions = [
        &value.on_tap,
        &value.on_hold,
        &value.on_double_tap,
        &value.on_tap_hold,
    ];
    let mut raws = [0u16; 4];
    let mut valid = true;
    for (slot, action) in actions.iter().enumerate() {
        match keycode::encode(action) {
            Ok(raw) => raws[slot] = raw,
            Err(error) => {
                errors.push(format!("tap dance {index}: {error}"));
                valid = false;
            }
        }
    }
    valid.then(|| PlanOp::TapDance {
        index,
        value: value.clone(),
        raws,
    })
}

pub fn plan_changes(
    changes: &[Change],
    snapshot: &Snapshot,
    unlocked: bool,
) -> Result<Vec<PlanOp>, Vec<String>> {
    let mut ops = Vec::new();
    let mut errors = Vec::new();
    let mut macro_edits: Vec<(u8, Vec<MacroStep>)> = Vec::new();
    let mut macro_requested = false;

    for change in changes {
        match change {
            Change::Key {
                layer,
                row,
                col,
                action,
            } => {
                if *layer >= snapshot.layer_count || *row >= snapshot.rows || *col >= snapshot.cols
                {
                    errors.push(format!(
                        "L{layer} R{row} C{col}: position is outside the keymap"
                    ));
                    continue;
                }
                match keycode::encode(action) {
                    Ok(raw) => ops.push(PlanOp::Key {
                        layer: *layer,
                        row: *row,
                        col: *col,
                        raw,
                    }),
                    Err(error) => errors.push(format!("L{layer} R{row} C{col}: {error}")),
                }
            }
            Change::Macro { index, steps } => {
                macro_requested = true;
                if *index >= snapshot.macro_count {
                    errors.push(format!(
                        "macro {index}: the pad only has {} macros",
                        snapshot.macro_count
                    ));
                    continue;
                }
                if let Some(existing) = macro_edits.iter_mut().find(|(slot, _)| *slot == *index) {
                    existing.1 = steps.clone();
                } else {
                    macro_edits.push((*index, steps.clone()));
                }
            }
            Change::TapDance { index, value } => {
                if *index as usize >= snapshot.tap_dances.len() {
                    errors.push(format!(
                        "tap dance {index}: the pad only has {} tap dances",
                        snapshot.tap_dances.len()
                    ));
                    continue;
                }
                if let Some(op) = tap_dance_op(*index, value, &mut errors) {
                    ops.push(op);
                }
            }
        }
    }

    if macro_requested {
        if !unlocked {
            errors.push("Unlock the pad to write macros".to_string());
        } else {
            let mut list = snapshot.macros.clone();
            for (index, steps) in &macro_edits {
                if let Some(slot) = list.get_mut(*index as usize) {
                    *slot = steps.clone();
                }
            }
            match macros::try_serialize(&list) {
                Ok(data) => {
                    let capacity = snapshot.macro_buffer_size as usize;
                    if data.len() > capacity {
                        errors.push(
                            CodecError::BufferTooLarge {
                                needed: data.len(),
                                capacity,
                            }
                            .to_string(),
                        );
                    } else {
                        ops.push(PlanOp::Macro { macros: list, data });
                    }
                }
                Err(error) => errors.push(format!("macros: {error}")),
            }
        }
    }

    if errors.is_empty() {
        Ok(ops)
    } else {
        Err(errors)
    }
}

pub fn plan_import(
    data: &VilData,
    snapshot: &Snapshot,
    unlocked: bool,
) -> Result<Vec<PlanOp>, Vec<String>> {
    let mut ops = Vec::new();
    let mut errors = Vec::new();

    for (layer, rows) in data
        .layout
        .iter()
        .enumerate()
        .take(snapshot.layer_count as usize)
    {
        for (row, cols) in rows.iter().enumerate().take(snapshot.rows as usize) {
            for (col, raw) in cols.iter().enumerate().take(snapshot.cols as usize) {
                let target = if *raw < 0 { 0 } else { *raw as u16 };
                let current = snapshot
                    .keymap
                    .get(layer)
                    .and_then(|row_map| row_map.get(row))
                    .and_then(|columns| columns.get(col));
                if let Some(entry) = current {
                    if entry.raw != target {
                        ops.push(PlanOp::Key {
                            layer: layer as u8,
                            row: row as u8,
                            col: col as u8,
                            raw: target,
                        });
                    }
                }
            }
        }
    }

    for (layer, entries) in data
        .encoder_layout
        .iter()
        .enumerate()
        .take(snapshot.layer_count as usize)
    {
        let available = snapshot
            .encoders
            .get(layer)
            .map(Vec::len)
            .unwrap_or_default();
        for (index, pair) in entries.iter().enumerate().take(available) {
            let ccw = if pair[0] < 0 { 0 } else { pair[0] as u16 };
            let cw = if pair[1] < 0 { 0 } else { pair[1] as u16 };
            let current = &snapshot.encoders[layer][index];
            if current.ccw.raw != ccw || current.cw.raw != cw {
                ops.push(PlanOp::Encoder {
                    layer: layer as u8,
                    index: index as u8,
                    ccw,
                    cw,
                });
            }
        }
    }

    if !data.macros.is_empty() {
        let mut list = snapshot.macros.clone();
        let mut changed = false;
        for (index, steps) in data
            .macros
            .iter()
            .enumerate()
            .take(snapshot.macro_count as usize)
        {
            if let Some(slot) = list.get_mut(index) {
                if *slot != *steps {
                    *slot = steps.clone();
                    changed = true;
                }
            }
        }
        if changed {
            if !unlocked {
                errors.push("Unlock the pad to write macros".to_string());
            } else {
                match macros::try_serialize(&list) {
                    Ok(bytes) => {
                        let capacity = snapshot.macro_buffer_size as usize;
                        if bytes.len() > capacity {
                            errors.push(
                                CodecError::BufferTooLarge {
                                    needed: bytes.len(),
                                    capacity,
                                }
                                .to_string(),
                            );
                        } else {
                            ops.push(PlanOp::Macro {
                                macros: list,
                                data: bytes,
                            });
                        }
                    }
                    Err(error) => errors.push(format!("macros: {error}")),
                }
            }
        }
    }

    for (index, dance) in data
        .tap_dance
        .iter()
        .enumerate()
        .take(snapshot.tap_dances.len())
    {
        let value = TapDanceEdit {
            on_tap: keycode::decode(dance.0),
            on_hold: keycode::decode(dance.1),
            on_double_tap: keycode::decode(dance.2),
            on_tap_hold: keycode::decode(dance.3),
            tapping_term: dance.4,
        };
        let current = &snapshot.tap_dances[index];
        if current.on_tap.raw != dance.0
            || current.on_hold.raw != dance.1
            || current.on_double_tap.raw != dance.2
            || current.on_tap_hold.raw != dance.3
            || current.tapping_term != dance.4
        {
            if let Some(op) = tap_dance_op(index as u8, &value, &mut errors) {
                ops.push(op);
            }
        }
    }

    for (index, values) in data.combo.iter().enumerate().take(snapshot.combos.len()) {
        let combo = Combo {
            keys: (0..4).map(|slot| keycode::entry(values[slot])).collect(),
            output: keycode::entry(values[4]),
        };
        if !combo_matches(&snapshot.combos[index], &combo) {
            ops.push(PlanOp::Combo {
                index: index as u8,
                combo,
            });
        }
    }

    if errors.is_empty() {
        Ok(ops)
    } else {
        Err(errors)
    }
}

fn combo_matches(left: &Combo, right: &Combo) -> bool {
    left.keys.len() == right.keys.len()
        && left
            .keys
            .iter()
            .zip(right.keys.iter())
            .all(|(a, b)| a.raw == b.raw)
        && left.output.raw == right.output.raw
}

fn combo_raw(combo: &Combo) -> Vec<u16> {
    combo
        .keys
        .iter()
        .map(|key| key.raw)
        .chain(std::iter::once(combo.output.raw))
        .collect()
}

pub struct RunOutcome {
    pub report: ApplyReport,
    pub lost: bool,
}

pub fn ensure_device(snapshot: &Snapshot, device_uid: &str) -> Result<(), String> {
    if snapshot.uid == device_uid {
        Ok(())
    } else {
        Err("These changes were made for a different keyboard".to_string())
    }
}

fn backups_dir(dir: &Path) -> PathBuf {
    dir.join("backups")
}

fn write_backup(dir: &Path, snapshot: &Snapshot, label: Option<&str>) -> Result<PathBuf, String> {
    let directory = backups_dir(dir);
    std::fs::create_dir_all(&directory).map_err(|error| format!("backup directory: {error}"))?;
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let name = match label {
        Some(label) => format!("{}-{label}-{timestamp}.vil", snapshot.uid),
        None => format!("{}-{timestamp}.vil", snapshot.uid),
    };
    let path = directory.join(name);
    let text = vil::to_vil(snapshot, &VilExtras::default());
    std::fs::write(&path, text).map_err(|error| format!("backup file: {error}"))?;
    Ok(path)
}

pub fn backup_snapshot(dir: &Path, snapshot: &Snapshot) -> Result<PathBuf, String> {
    write_backup(dir, snapshot, None)
}

pub fn preflash_backup(dir: &Path, snapshot: &Snapshot) -> Result<PathBuf, String> {
    write_backup(dir, snapshot, Some("preflash"))
}

pub fn unlock_required(unlocked: bool) -> Result<(), String> {
    if unlocked {
        Ok(())
    } else {
        Err("Unlock the keyboard first".to_string())
    }
}

pub fn reboot_to_bootloader<T: Transport>(
    client: &mut VialClient<T>,
    dir: &Path,
    snapshot: &Snapshot,
    unlocked: bool,
) -> Result<PathBuf, String> {
    unlock_required(unlocked)?;
    let path = preflash_backup(dir, snapshot)?;
    client
        .bootloader_jump()
        .map_err(|error| error.to_string())?;
    Ok(path)
}

pub fn has_backup(dir: &Path, uid: &str) -> bool {
    let prefix = format!("{uid}-");
    let Ok(entries) = std::fs::read_dir(backups_dir(dir)) else {
        return false;
    };
    entries
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
}

pub fn ensure_initial_backup(dir: &Path, snapshot: &Snapshot) -> Result<Option<PathBuf>, String> {
    if has_backup(dir, &snapshot.uid) {
        return Ok(None);
    }
    write_backup(dir, snapshot, Some("initial")).map(Some)
}

struct Outcome {
    applied: u32,
    lost: bool,
    errors: Vec<String>,
}

fn execute<T: Transport>(
    client: &mut VialClient<T>,
    ops: &[PlanOp],
    progress: &mut dyn FnMut(ApplyProgress),
) -> Outcome {
    let total = ops.len() as u32;
    let mut outcome = Outcome {
        applied: 0,
        lost: false,
        errors: Vec::new(),
    };
    for op in ops {
        let label = op.label();
        let result = match op {
            PlanOp::Key {
                layer,
                row,
                col,
                raw,
            } => client.set_keycode(*layer, *row, *col, *raw),
            PlanOp::Encoder {
                layer,
                index,
                ccw,
                cw,
            } => client
                .set_encoder(*layer, *index, 0, *ccw)
                .and_then(|()| client.set_encoder(*layer, *index, 1, *cw)),
            PlanOp::Macro { data, .. } => client.write_macro_buffer(data),
            PlanOp::TapDance { index, value, .. } => client.set_tap_dance(*index, value),
            PlanOp::Combo { index, combo } => client.set_combo(*index, combo),
        };
        match result {
            Ok(()) => {
                outcome.applied += 1;
                progress(ApplyProgress {
                    done: outcome.applied,
                    total,
                    label,
                });
            }
            Err(error) => {
                outcome.errors.push(format!("{label}: {error}"));
                if is_transport_error(&error) {
                    outcome.lost = true;
                    break;
                }
            }
        }
    }
    outcome
}

fn verify(ops: &[PlanOp], snapshot: &Snapshot) -> bool {
    ops.iter().all(|op| match op {
        PlanOp::Key {
            layer,
            row,
            col,
            raw,
        } => {
            snapshot
                .keymap
                .get(*layer as usize)
                .and_then(|rows| rows.get(*row as usize))
                .and_then(|columns| columns.get(*col as usize))
                .map(|entry| entry.raw)
                == Some(*raw)
        }
        PlanOp::Encoder {
            layer,
            index,
            ccw,
            cw,
        } => {
            snapshot
                .encoders
                .get(*layer as usize)
                .and_then(|entries| entries.get(*index as usize))
                .map(|entry| (entry.ccw.raw, entry.cw.raw))
                == Some((*ccw, *cw))
        }
        PlanOp::Macro { macros, .. } => snapshot.macros == *macros,
        PlanOp::TapDance { index, raws, value } => snapshot
            .tap_dances
            .get(*index as usize)
            .map(|dance| {
                [
                    dance.on_tap.raw,
                    dance.on_hold.raw,
                    dance.on_double_tap.raw,
                    dance.on_tap_hold.raw,
                ] == *raws
                    && dance.tapping_term == value.tapping_term
            })
            .unwrap_or(false),
        PlanOp::Combo { index, combo } => snapshot
            .combos
            .get(*index as usize)
            .map(|current| combo_raw(current) == combo_raw(combo))
            .unwrap_or(false),
    })
}

pub fn run_plan<T: Transport>(
    client: &mut VialClient<T>,
    snapshot: &mut Snapshot,
    ops: &[PlanOp],
    backup_dir: Option<&Path>,
    progress: &mut dyn FnMut(ApplyProgress),
) -> RunOutcome {
    let mut backup_path = None;
    if let Some(dir) = backup_dir {
        match backup_snapshot(dir, snapshot) {
            Ok(path) => backup_path = Some(path.to_string_lossy().into_owned()),
            Err(error) => {
                return RunOutcome {
                    report: ApplyReport {
                        applied: 0,
                        verified: false,
                        backup_path: None,
                        errors: vec![error],
                    },
                    lost: false,
                }
            }
        }
    }

    let mut outcome = execute(client, ops, progress);
    let verified = if ops.is_empty() {
        outcome.errors.is_empty()
    } else {
        match refresh_snapshot(client, snapshot) {
            Ok(()) => outcome.errors.is_empty() && verify(ops, snapshot),
            Err(error) => {
                if is_transport_error(&error) {
                    outcome.lost = true;
                }
                outcome.errors.push(format!("verify: {error}"));
                false
            }
        }
    };

    RunOutcome {
        report: ApplyReport {
            applied: outcome.applied,
            verified,
            backup_path,
            errors: outcome.errors,
        },
        lost: outcome.lost,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::read_snapshot;
    use crate::model::{Action, LayerOp, Mod, ModSet};
    use crate::vial::mock::MockDevice;
    use crate::vial::VialError;

    fn snapshot() -> Snapshot {
        let mut client = VialClient::new(MockDevice::padlet());
        read_snapshot(&mut client, "kowgary16").unwrap()
    }

    fn key(layer: u8, row: u8, col: u8, action: Action) -> Change {
        Change::Key {
            layer,
            row,
            col,
            action,
        }
    }

    #[test]
    fn apply_rejects_changes_for_a_different_keyboard() {
        let snapshot = snapshot();
        assert_eq!(
            ensure_device(&snapshot, "24a02dc8933511ee").unwrap_err(),
            "These changes were made for a different keyboard"
        );
        assert!(ensure_device(&snapshot, &snapshot.uid).is_ok());
    }

    #[test]
    fn initial_backup_is_written_once_per_uid() {
        let dir = std::env::temp_dir().join(format!("padlet-initial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let snapshot = snapshot();

        let first = ensure_initial_backup(&dir, &snapshot)
            .unwrap()
            .expect("first backup");
        let name = first.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(&format!("{}-initial-", snapshot.uid)));
        assert!(first.exists());
        assert!(has_backup(&dir, &snapshot.uid));
        assert!(ensure_initial_backup(&dir, &snapshot).unwrap().is_none());

        let mut other = snapshot.clone();
        other.uid = "24a02dc8933511ee".to_string();
        let second = ensure_initial_backup(&dir, &other)
            .unwrap()
            .expect("second device backup");
        assert!(second
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("24a02dc8933511ee-initial-"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn initial_backup_is_skipped_when_a_backup_exists() {
        let dir = std::env::temp_dir().join(format!("padlet-existing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let snapshot = snapshot();
        let backups = dir.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(
            backups.join(format!("{}-20250101-000000.vil", snapshot.uid)),
            "{}",
        )
        .unwrap();
        assert!(ensure_initial_backup(&dir, &snapshot).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reboot_refuses_when_locked() {
        let dir = std::env::temp_dir().join(format!("padlet-reboot-locked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let snapshot = snapshot();
        let mut client = VialClient::new(MockDevice::padlet());
        assert_eq!(
            reboot_to_bootloader(&mut client, &dir, &snapshot, false).unwrap_err(),
            "Unlock the keyboard first"
        );
        assert!(!dir.join("backups").exists());
        assert!(client.transport_mut().requests.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reboot_writes_backup_before_jump() {
        let dir = std::env::temp_dir().join(format!("padlet-reboot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let snapshot = snapshot();
        let mut client = VialClient::new(MockDevice::padlet());
        let path = reboot_to_bootloader(&mut client, &dir, &snapshot, true).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(&format!("{}-preflash-", snapshot.uid)));
        assert!(path.exists());
        let requests = &client.transport_mut().requests;
        assert_eq!(requests.last().unwrap()[0], 0x0B);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn jump_io_error_after_send_is_success() {
        struct FailingJump {
            inner: MockDevice,
        }
        impl Transport for FailingJump {
            fn xfer(&mut self, req: &[u8; 32]) -> Result<[u8; 32], VialError> {
                if req[0] == 0x0B {
                    return Err(VialError::Transport("device rebooted".to_string()));
                }
                self.inner.xfer(req)
            }
        }

        let dir = std::env::temp_dir().join(format!("padlet-reboot-io-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let snapshot = snapshot();
        let mut client = VialClient::new(FailingJump {
            inner: MockDevice::padlet(),
        });
        let path = reboot_to_bootloader(&mut client, &dir, &snapshot, true).unwrap();
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unlock_requirement_error_is_exact() {
        assert!(unlock_required(true).is_ok());
        assert_eq!(
            unlock_required(false).unwrap_err(),
            "Unlock the keyboard first"
        );
    }

    #[test]
    fn validation_rejects_out_of_range_and_bad_actions() {
        let snapshot = snapshot();
        let changes = vec![
            key(
                0,
                0,
                0,
                Action::Key {
                    code: "KC_A".to_string(),
                },
            ),
            key(
                0,
                4,
                0,
                Action::Key {
                    code: "KC_A".to_string(),
                },
            ),
            key(
                10,
                0,
                0,
                Action::Key {
                    code: "KC_A".to_string(),
                },
            ),
            key(
                0,
                0,
                1,
                Action::Key {
                    code: "NOT_A_KEY".to_string(),
                },
            ),
        ];
        let errors = plan_changes(&changes, &snapshot, true).unwrap_err();
        assert_eq!(errors.len(), 3);
        assert!(errors[0].contains("outside the keymap"));
        assert!(errors[2].contains("unknown keycode name"));
    }

    #[test]
    fn macro_changes_require_unlock() {
        let snapshot = snapshot();
        let changes = vec![Change::Macro {
            index: 0,
            steps: vec![MacroStep::Tap {
                code: "KC_A".to_string(),
            }],
        }];
        let errors = plan_changes(&changes, &snapshot, false).unwrap_err();
        assert_eq!(errors, vec!["Unlock the pad to write macros"]);
        let ops = plan_changes(&changes, &snapshot, true).unwrap();
        assert!(matches!(ops[0], PlanOp::Macro { .. }));
    }

    #[test]
    fn tap_dance_validation_checks_index_and_actions() {
        let snapshot = snapshot();
        let invalid = TapDanceEdit {
            on_tap: Action::Key {
                code: "NOT_A_KEY".to_string(),
            },
            on_hold: Action::None,
            on_double_tap: Action::Transparent,
            on_tap_hold: Action::None,
            tapping_term: 175,
        };
        let errors = plan_changes(
            &[Change::TapDance {
                index: 0,
                value: invalid,
            }],
            &snapshot,
            true,
        )
        .unwrap_err();
        assert!(errors[0].contains("unknown keycode name"));

        let value = TapDanceEdit {
            on_tap: Action::Key {
                code: "KC_A".to_string(),
            },
            on_hold: Action::None,
            on_double_tap: Action::Transparent,
            on_tap_hold: Action::None,
            tapping_term: 175,
        };
        let ops = plan_changes(&[Change::TapDance { index: 0, value }], &snapshot, true).unwrap();
        assert!(matches!(ops[0], PlanOp::TapDance { .. }));

        let out_of_range = plan_changes(
            &[Change::TapDance {
                index: 99,
                value: TapDanceEdit {
                    on_tap: Action::None,
                    on_hold: Action::None,
                    on_double_tap: Action::None,
                    on_tap_hold: Action::None,
                    tapping_term: 200,
                },
            }],
            &snapshot,
            true,
        )
        .unwrap_err();
        assert!(out_of_range[0].contains("only has"));
    }

    #[test]
    fn writes_keys_against_mock_and_verifies() {
        let mut client = VialClient::new(MockDevice::padlet());
        let mut current = read_snapshot(&mut client, "kowgary16").unwrap();
        let ops = plan_changes(
            &[key(
                0,
                0,
                0,
                Action::Key {
                    code: "KC_A".to_string(),
                },
            )],
            &current,
            false,
        )
        .unwrap();
        let mut progress = Vec::new();
        let outcome = run_plan(&mut client, &mut current, &ops, None, &mut |event| {
            progress.push(event)
        });
        assert!(outcome.report.errors.is_empty());
        assert_eq!(outcome.report.applied, 1);
        assert!(outcome.report.verified);
        assert_eq!(progress.len(), 1);
        assert_eq!(progress[0].done, 1);
        assert_eq!(progress[0].total, 1);
        assert_eq!(current.keymap[0][0][0].raw, 0x0004);
    }

    #[test]
    fn writes_macros_and_tap_dances_against_mock() {
        let mut client = VialClient::new(MockDevice::padlet());
        let mut current = read_snapshot(&mut client, "kowgary16").unwrap();
        let ops = plan_changes(
            &[
                Change::Macro {
                    index: 0,
                    steps: vec![MacroStep::Text {
                        text: "hi".to_string(),
                    }],
                },
                Change::TapDance {
                    index: 1,
                    value: TapDanceEdit {
                        on_tap: Action::Key {
                            code: "KC_B".to_string(),
                        },
                        on_hold: Action::None,
                        on_double_tap: Action::Transparent,
                        on_tap_hold: Action::Layer {
                            op: LayerOp::Mo,
                            layer: 2,
                        },
                        tapping_term: 150,
                    },
                },
            ],
            &current,
            true,
        )
        .unwrap();
        let outcome = run_plan(&mut client, &mut current, &ops, None, &mut |_| {});
        assert!(outcome.report.errors.is_empty());
        assert_eq!(outcome.report.applied, 2);
        assert!(outcome.report.verified);
        assert_eq!(
            current.macros[0][0],
            MacroStep::Text {
                text: "hi".to_string()
            }
        );
        assert_eq!(current.tap_dances[1].on_tap.raw, 0x0005);
        assert_eq!(current.tap_dances[1].tapping_term, 150);
    }

    #[test]
    fn backup_file_is_written_before_writes() {
        let dir = std::env::temp_dir().join(format!("padlet-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut client = VialClient::new(MockDevice::padlet());
        let mut current = read_snapshot(&mut client, "kowgary16").unwrap();
        let ops = plan_changes(
            &[key(
                0,
                0,
                0,
                Action::Key {
                    code: "KC_A".to_string(),
                },
            )],
            &current,
            false,
        )
        .unwrap();
        let outcome = run_plan(&mut client, &mut current, &ops, Some(&dir), &mut |_| {});
        assert!(outcome.report.verified);
        let backup = outcome.report.backup_path.expect("backup path");
        assert!(backup.ends_with(".vil"));
        let text = std::fs::read_to_string(&backup).unwrap();
        assert!(text.contains("\"layout\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_diff_only_touches_changed_data() {
        let base = snapshot();
        let mut modified = base.clone();
        modified.keymap[0][0][0] = keycode::entry(0x0005);
        modified.encoders[0][0].cw = keycode::entry(0x00AE);
        modified.macros[0] = vec![MacroStep::Tap {
            code: "KC_B".to_string(),
        }];
        let text = vil::to_vil(&modified, &VilExtras::default());
        let data = vil::from_vil(&text).unwrap();

        let locked = plan_import(&data, &base, false).unwrap_err();
        assert_eq!(locked, vec!["Unlock the pad to write macros"]);

        let ops = plan_import(&data, &base, true).unwrap();
        let keys = ops
            .iter()
            .filter(|op| matches!(op, PlanOp::Key { .. }))
            .count();
        let encoders = ops
            .iter()
            .filter(|op| matches!(op, PlanOp::Encoder { .. }))
            .count();
        let macros = ops
            .iter()
            .filter(|op| matches!(op, PlanOp::Macro { .. }))
            .count();
        assert_eq!(keys, 1);
        assert_eq!(encoders, 1);
        assert_eq!(macros, 1);
        assert!(matches!(
            ops[0],
            PlanOp::Key {
                layer: 0,
                row: 0,
                col: 0,
                raw: 5
            }
        ));
        assert!(matches!(
            ops[1],
            PlanOp::Encoder {
                layer: 0,
                index: 0,
                ccw: 0x00AA,
                cw: 0x00AE
            }
        ));

        let mut client = VialClient::new(MockDevice::padlet());
        let mut current = base.clone();
        let outcome = run_plan(&mut client, &mut current, &ops, None, &mut |_| {});
        assert!(outcome.report.errors.is_empty());
        assert_eq!(outcome.report.applied, 3);
        assert!(outcome.report.verified);
        assert_eq!(current.keymap[0][0][0].raw, 0x0005);
        assert_eq!(current.encoders[0][0].cw.raw, 0x00AE);
        assert_eq!(
            current.macros[0],
            vec![MacroStep::Tap {
                code: "KC_B".to_string()
            }]
        );
    }

    #[test]
    fn import_with_identical_data_has_no_ops() {
        let base = snapshot();
        let text = vil::to_vil(&base, &VilExtras::default());
        let data = vil::from_vil(&text).unwrap();
        assert!(plan_import(&data, &base, false).unwrap().is_empty());
    }

    #[test]
    fn combo_raw_includes_output() {
        let combo = Combo {
            keys: (1..5).map(keycode::entry).collect(),
            output: keycode::entry(9),
        };
        assert_eq!(combo_raw(&combo), vec![1, 2, 3, 4, 9]);
        assert!(combo_matches(&combo, &combo));
    }

    #[test]
    fn modifier_action_encodes() {
        let action = Action::Shortcut {
            mods: ModSet {
                mods: vec![Mod::Gui],
                right: false,
            },
            code: "KC_C".to_string(),
        };
        assert_eq!(keycode::encode(&action).unwrap(), 0x0806);
    }
}
