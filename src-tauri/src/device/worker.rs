use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use hidapi::HidApi;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

use crate::apply::{self, PlanOp, RunOutcome};
use crate::audio::KeySoundPlayer;
use crate::device::{hid, is_transport_error, read_snapshot};
use crate::layer::{self, LayerEngine};
use crate::model::{
    ApplyProgress, ApplyReport, Change, ConnectionState, DeviceStatus, LayerState, PressedKeys,
    Profile, RebootReport, Snapshot, UnlockProgress,
};
use crate::profile;
use crate::vial::{UnlockStatus, VialClient};
use crate::vil;

const SEARCH_INTERVAL: Duration = Duration::from_millis(1000);
const MATRIX_INTERVAL: Duration = Duration::from_millis(16);
const LOCKED_INTERVAL: Duration = Duration::from_millis(250);
const UNLOCK_INTERVAL: Duration = Duration::from_millis(200);
const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(1000);

pub enum Request {
    Status(oneshot::Sender<DeviceStatus>),
    Snapshot(oneshot::Sender<Option<Snapshot>>),
    Refresh(oneshot::Sender<Result<Snapshot, String>>),
    LayerState(oneshot::Sender<LayerState>),
    ResetLayer(oneshot::Sender<LayerState>),
    Unlock(oneshot::Sender<Result<(), String>>),
    UnlockCancel(oneshot::Sender<Result<(), String>>),
    Apply {
        device_uid: String,
        changes: Vec<Change>,
        backup: bool,
        reply: oneshot::Sender<ApplyReport>,
    },
    ExportVil {
        path: PathBuf,
        reply: oneshot::Sender<Result<(), String>>,
    },
    ImportVil {
        path: PathBuf,
        reply: oneshot::Sender<ApplyReport>,
    },
    Profile(oneshot::Sender<Profile>),
    SaveProfile {
        profile: Profile,
        reply: oneshot::Sender<Result<Profile, String>>,
    },
    RebootBootloader(oneshot::Sender<Result<RebootReport, String>>),
}

pub struct WorkerHandle {
    sender: Mutex<Sender<Request>>,
}

impl WorkerHandle {
    pub(crate) fn send(&self, request: Request) -> Result<(), String> {
        self.sender
            .lock()
            .map_err(|_| "device worker is unavailable".to_string())?
            .send(request)
            .map_err(|_| "device worker has stopped".to_string())
    }

    pub(crate) async fn ask<T>(
        &self,
        make: impl FnOnce(oneshot::Sender<T>) -> Request,
    ) -> Result<T, String> {
        let (sender, receiver) = oneshot::channel();
        self.send(make(sender))?;
        receiver
            .await
            .map_err(|_| "device worker has stopped".to_string())
    }
}

pub fn start(app: AppHandle) -> WorkerHandle {
    let (sender, receiver) = mpsc::channel();
    let worker = Worker::new(app);
    let _ = thread::Builder::new()
        .name("padlet-device".to_string())
        .spawn(move || worker.run(receiver));
    WorkerHandle {
        sender: Mutex::new(sender),
    }
}

struct Connection {
    client: VialClient<hid::HidTransport>,
    snapshot: Snapshot,
    name: String,
    hid_path: String,
    unlocked: bool,
    padlet_firmware: bool,
}

struct UnlockFlow {
    keys: Vec<(u8, u8)>,
    counter: u8,
}

impl UnlockFlow {
    fn cancelled(self) -> UnlockProgress {
        UnlockProgress {
            unlocked: false,
            in_progress: false,
            counter: self.counter,
            keys: self.keys,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TickAction {
    Search,
    PollUnlock,
    PollMatrix,
    Heartbeat,
    Idle,
}

#[allow(clippy::too_many_arguments)]
fn tick_action(
    connected: bool,
    unlocking: bool,
    unlocked: bool,
    now: Instant,
    next_search: Instant,
    next_unlock: Instant,
    next_matrix: Instant,
    next_heartbeat: Instant,
) -> TickAction {
    if !connected {
        return if now >= next_search {
            TickAction::Search
        } else {
            TickAction::Idle
        };
    }
    if unlocking {
        return if now >= next_unlock {
            TickAction::PollUnlock
        } else {
            TickAction::Idle
        };
    }
    if unlocked {
        if now >= next_matrix {
            TickAction::PollMatrix
        } else {
            TickAction::Idle
        }
    } else if now >= next_heartbeat {
        TickAction::Heartbeat
    } else {
        TickAction::Idle
    }
}

struct Worker {
    app: AppHandle,
    dir: PathBuf,
    api: Option<HidApi>,
    conn: Option<Connection>,
    status: DeviceStatus,
    profile: Option<Profile>,
    engine: LayerEngine,
    unlocking: Option<UnlockFlow>,
    next_search: Instant,
    next_matrix: Instant,
    next_unlock: Instant,
    next_heartbeat: Instant,
    last_keys: Vec<(u8, u8)>,
    sounds: KeySoundPlayer,
    last_layer: Option<LayerState>,
    search_message: Option<String>,
}

fn searching_status() -> DeviceStatus {
    DeviceStatus {
        state: ConnectionState::Searching,
        device_name: None,
        hid_path: None,
        unlocked: false,
        padlet_firmware: false,
        message: None,
    }
}

fn searching_with_message(message: Option<String>) -> DeviceStatus {
    DeviceStatus {
        message,
        ..searching_status()
    }
}

fn newly_pressed(pressed: &[(u8, u8)], previous: &[(u8, u8)]) -> Vec<(u8, u8)> {
    pressed
        .iter()
        .copied()
        .filter(|key| !previous.contains(key))
        .collect()
}

fn heartbeat_unlocked(already_unlocked: bool, status: &UnlockStatus) -> bool {
    !already_unlocked && status.unlocked
}

fn error_report(message: String) -> ApplyReport {
    ApplyReport {
        applied: 0,
        verified: false,
        backup_path: None,
        errors: vec![message],
    }
}

impl Worker {
    fn new(app: AppHandle) -> Self {
        let dir = app
            .path()
            .app_config_dir()
            .unwrap_or_else(|_| std::env::temp_dir().join("padlet"));
        profile::migrate(&dir);
        Self {
            app,
            dir,
            api: None,
            conn: None,
            status: searching_status(),
            profile: None,
            engine: LayerEngine::new(),
            unlocking: None,
            next_search: Instant::now(),
            next_matrix: Instant::now(),
            next_unlock: Instant::now(),
            next_heartbeat: Instant::now(),
            last_keys: Vec::new(),
            sounds: KeySoundPlayer::new(),
            last_layer: None,
            search_message: None,
        }
    }

    fn run(mut self, receiver: Receiver<Request>) {
        let _ = self.app.emit("device://status", &self.status);
        self.tick();
        loop {
            match receiver.recv_timeout(self.wait_duration()) {
                Ok(request) => self.handle(request),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.tick();
        }
    }

    fn wait_duration(&self) -> Duration {
        let now = Instant::now();
        if self.conn.is_none() {
            if self.api.is_none() {
                return SEARCH_INTERVAL;
            }
            return self.next_search.saturating_duration_since(now);
        }
        if self.unlocking.is_some() {
            return self.next_unlock.saturating_duration_since(now);
        }
        if self.conn.as_ref().is_some_and(|conn| conn.unlocked) {
            return MATRIX_INTERVAL;
        }
        LOCKED_INTERVAL
    }

    fn emit<T: Serialize + Clone>(&self, event: &str, payload: &T) {
        let _ = self.app.emit(event, payload);
    }

    fn set_status(&mut self, status: DeviceStatus) {
        if self.status != status {
            self.status = status.clone();
            self.emit("device://status", &status);
        }
    }

    fn connected_status(&self, unlocked: bool) -> DeviceStatus {
        match &self.conn {
            Some(conn) => DeviceStatus {
                state: ConnectionState::Connected,
                device_name: Some(conn.name.clone()),
                hid_path: Some(conn.hid_path.clone()),
                unlocked,
                padlet_firmware: conn.padlet_firmware,
                message: None,
            },
            None => searching_status(),
        }
    }

    fn emit_layer(&mut self, state: LayerState) {
        if self.last_layer != Some(state) {
            self.last_layer = Some(state);
            self.emit("device://layer", &state);
        }
    }

    fn emit_layer_state(&mut self) {
        let state = self.engine.state();
        self.emit_layer(state);
    }

    fn adopt_profile(&mut self) {
        let Some(conn) = &self.conn else {
            self.profile = None;
            return;
        };
        let uid = conn.snapshot.uid.clone();
        let layer_count = conn.snapshot.layer_count;
        let mut profile = profile::load_for(&self.dir, &uid);
        profile::normalize(&mut profile, layer_count);
        let changed = profile::prune(&mut profile, &conn.snapshot);
        if changed {
            let _ = profile::save_for(&self.dir, &uid, &profile);
        }
        self.profile = Some(profile.clone());
        self.emit("profile://changed", &profile);
    }

    fn prune_profile(&mut self) {
        let Some(uid) = self.conn.as_ref().map(|conn| conn.snapshot.uid.clone()) else {
            self.profile = None;
            return;
        };
        let matches = self
            .profile
            .as_ref()
            .is_some_and(|profile| profile.device_uid.as_deref() == Some(uid.as_str()));
        if !matches {
            self.adopt_profile();
            return;
        }
        let changed = match (&self.conn, self.profile.as_mut()) {
            (Some(conn), Some(profile)) => profile::prune(profile, &conn.snapshot),
            _ => return,
        };
        if changed {
            if let Some(profile) = &self.profile {
                let _ = profile::save_for(&self.dir, &uid, profile);
                self.emit("profile://changed", profile);
            }
        }
    }

    fn disconnect(&mut self) {
        self.disconnect_with_message(None);
    }

    fn disconnect_with_message(&mut self, message: Option<String>) {
        self.conn = None;
        self.profile = None;
        self.unlocking = None;
        self.engine.reset();
        self.last_keys.clear();
        self.last_layer = None;
        self.next_search = Instant::now();
        self.next_heartbeat = Instant::now();
        self.search_message = message.clone();
        self.emit("device://keys", &PressedKeys { keys: Vec::new() });
        self.set_status(searching_with_message(message));
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if self.conn.is_none() && self.api.is_none() {
            match HidApi::new() {
                Ok(api) => {
                    self.api = Some(api);
                    self.next_search = now;
                }
                Err(error) => {
                    self.set_status(DeviceStatus {
                        state: ConnectionState::Error,
                        device_name: None,
                        hid_path: None,
                        unlocked: false,
                        padlet_firmware: false,
                        message: Some(error.to_string()),
                    });
                    return;
                }
            }
        }
        let unlocked = self.conn.as_ref().is_some_and(|conn| conn.unlocked);
        match tick_action(
            self.conn.is_some(),
            self.unlocking.is_some(),
            unlocked,
            now,
            self.next_search,
            self.next_unlock,
            self.next_matrix,
            self.next_heartbeat,
        ) {
            TickAction::Search => {
                self.next_search = now + SEARCH_INTERVAL;
                self.try_connect(now);
            }
            TickAction::PollUnlock => {
                self.next_unlock = now + UNLOCK_INTERVAL;
                self.poll_unlock(now);
            }
            TickAction::PollMatrix => {
                self.next_matrix = now + MATRIX_INTERVAL;
                self.poll_matrix(now);
            }
            TickAction::Heartbeat => {
                self.next_heartbeat = now + HEARTBEAT_INTERVAL;
                self.heartbeat(now);
            }
            TickAction::Idle => {}
        }
    }

    fn heartbeat(&mut self, now: Instant) {
        let observed = match self.conn.as_mut() {
            Some(conn) => conn.client.unlock_status(),
            None => return,
        };
        match observed {
            Ok(status) => {
                let already_unlocked = self.conn.as_ref().is_some_and(|conn| conn.unlocked);
                if !heartbeat_unlocked(already_unlocked, &status) {
                    return;
                }
                if let Some(conn) = &mut self.conn {
                    conn.unlocked = true;
                }
                self.next_matrix = now;
                let device_status = self.connected_status(true);
                self.set_status(device_status);
                self.emit(
                    "device://unlock",
                    &UnlockProgress {
                        unlocked: true,
                        in_progress: false,
                        counter: 0,
                        keys: status.keys,
                    },
                );
                self.emit_current_layer();
            }
            Err(error) => {
                if is_transport_error(&error) {
                    self.disconnect();
                }
            }
        }
    }

    fn try_connect(&mut self, now: Instant) {
        let Some(api) = self.api.as_mut() else {
            return;
        };
        if api.refresh_devices().is_err() {
            return;
        }
        let Some(info) = hid::find_device(api) else {
            self.set_status(searching_with_message(self.search_message.clone()));
            return;
        };
        let name = info
            .product_string()
            .map(str::to_string)
            .unwrap_or_else(|| "Padlet".to_string());
        let path = info.path().to_string_lossy().into_owned();
        let transport = match hid::open(api, &info) {
            Ok(transport) => transport,
            Err(hid::OpenError::PermissionDenied(message)) => {
                self.set_status(DeviceStatus {
                    state: ConnectionState::PermissionDenied,
                    device_name: Some(name),
                    hid_path: Some(path),
                    unlocked: false,
                    padlet_firmware: false,
                    message: Some(message),
                });
                return;
            }
            Err(hid::OpenError::Failed(message)) => {
                self.set_status(DeviceStatus {
                    state: ConnectionState::Error,
                    device_name: Some(name),
                    hid_path: Some(path),
                    unlocked: false,
                    padlet_firmware: false,
                    message: Some(message),
                });
                return;
            }
        };

        let mut client = VialClient::new(transport);
        let snapshot = match read_snapshot(&mut client, &name) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.set_status(DeviceStatus {
                    state: ConnectionState::Error,
                    device_name: Some(name),
                    hid_path: Some(path),
                    unlocked: false,
                    padlet_firmware: false,
                    message: Some(error.to_string()),
                });
                return;
            }
        };
        let unlock = match client.unlock_status() {
            Ok(unlock) => unlock,
            Err(error) => {
                self.set_status(DeviceStatus {
                    state: ConnectionState::Error,
                    device_name: Some(name),
                    hid_path: Some(path),
                    unlocked: false,
                    padlet_firmware: false,
                    message: Some(error.to_string()),
                });
                return;
            }
        };
        let padlet_layer = match client.padlet_layer_state() {
            Ok(layer) => layer,
            Err(error) => {
                self.set_status(DeviceStatus {
                    state: ConnectionState::Error,
                    device_name: Some(name),
                    hid_path: Some(path),
                    unlocked: false,
                    padlet_firmware: false,
                    message: Some(error.to_string()),
                });
                return;
            }
        };

        let unlocked = unlock.unlocked;
        let padlet_firmware = padlet_layer.is_some();
        self.conn = Some(Connection {
            client,
            snapshot,
            name,
            hid_path: path,
            unlocked,
            padlet_firmware,
        });
        self.unlocking = None;
        self.engine.reset();
        self.last_keys.clear();
        self.last_layer = None;
        self.next_matrix = now;
        self.next_heartbeat = now + HEARTBEAT_INTERVAL;
        self.search_message = None;
        let status = self.connected_status(unlocked);
        self.set_status(status);
        if let Some(conn) = &self.conn {
            self.emit("device://snapshot", &conn.snapshot);
            crate::fit_hud(&self.app, conn.snapshot.rows, conn.snapshot.cols);
            let _ = apply::ensure_initial_backup(&self.dir, &conn.snapshot);
        }
        match padlet_layer {
            Some((layer_mask, default_mask)) => {
                self.emit_layer(layer::firmware_state(layer_mask, default_mask));
            }
            None => self.emit_layer_state(),
        }
        self.adopt_profile();
    }

    fn play_key_sounds(&self, fresh: &[(u8, u8)], cols: u8) {
        if fresh.is_empty() {
            return;
        }
        let Some(state) = self.app.try_state::<crate::settings::SettingsState>() else {
            return;
        };
        let settings = state.get();
        if !settings.key_sounds || settings.key_sound_volume == 0 {
            return;
        }
        self.sounds.play(fresh, cols, settings.key_sound_volume);
    }

    fn poll_matrix(&mut self, now: Instant) {
        let firmware = self.conn.as_ref().is_some_and(|conn| conn.padlet_firmware);
        let pressed = {
            let Some(conn) = self.conn.as_mut() else {
                return;
            };
            match conn
                .client
                .matrix_state(conn.snapshot.rows, conn.snapshot.cols)
            {
                Ok(pressed) => pressed,
                Err(error) => {
                    if is_transport_error(&error) {
                        self.disconnect();
                    }
                    return;
                }
            }
        };

        let previous = self.last_keys.clone();
        if pressed != previous {
            let fresh = newly_pressed(&pressed, &previous);
            let cols = self
                .conn
                .as_ref()
                .map(|conn| conn.snapshot.cols)
                .unwrap_or(4);
            if !firmware {
                for key in &fresh {
                    let Some(conn) = &self.conn else {
                        return;
                    };
                    self.engine.press(key.0, key.1, now, &conn.snapshot.keymap);
                }
                for key in &previous {
                    if !pressed.contains(key) {
                        self.engine.release(key.0, key.1, now);
                    }
                }
            }
            self.play_key_sounds(&fresh, cols);
            self.last_keys = pressed.clone();
            self.emit("device://keys", &PressedKeys { keys: pressed });
        }
        if firmware {
            self.refresh_firmware_layer();
        } else {
            self.engine.tick(now);
            self.emit_layer_state();
        }
    }

    fn refresh_firmware_layer(&mut self) -> Option<LayerState> {
        let observed = match self.conn.as_mut() {
            Some(conn) => conn.client.padlet_layer_state(),
            None => return None,
        };
        match observed {
            Ok(Some((layer_mask, default_mask))) => {
                let state = layer::firmware_state(layer_mask, default_mask);
                self.emit_layer(state);
                Some(state)
            }
            Ok(None) => None,
            Err(error) => {
                if is_transport_error(&error) {
                    self.disconnect();
                }
                None
            }
        }
    }

    fn emit_current_layer(&mut self) {
        let firmware = self.conn.as_ref().is_some_and(|conn| conn.padlet_firmware);
        if firmware {
            self.refresh_firmware_layer();
        } else {
            self.emit_layer_state();
        }
    }

    fn start_unlock(&mut self) -> Result<(), String> {
        if self.unlocking.is_some() {
            return Ok(());
        }
        let now = Instant::now();
        let (keys, unlocked) = {
            let Some(conn) = self.conn.as_mut() else {
                return Err("Keyboard is not connected".to_string());
            };
            let status = conn
                .client
                .unlock_status()
                .map_err(|error| error.to_string())?;
            (status.keys, status.unlocked)
        };
        if unlocked {
            if let Some(conn) = &mut self.conn {
                conn.unlocked = true;
            }
            let status = self.connected_status(true);
            self.set_status(status);
            return Ok(());
        }
        {
            let Some(conn) = self.conn.as_mut() else {
                return Err("Keyboard is not connected".to_string());
            };
            conn.client
                .unlock_start()
                .map_err(|error| error.to_string())?;
        }
        self.unlocking = Some(UnlockFlow {
            keys: keys.clone(),
            counter: 0,
        });
        self.next_unlock = now + UNLOCK_INTERVAL;
        self.emit(
            "device://unlock",
            &UnlockProgress {
                unlocked: false,
                in_progress: true,
                counter: 0,
                keys,
            },
        );
        Ok(())
    }

    fn poll_unlock(&mut self, now: Instant) {
        let Some(keys) = self.unlocking.as_ref().map(|flow| flow.keys.clone()) else {
            return;
        };
        let polled = match self.conn.as_mut() {
            Some(conn) => conn.client.unlock_poll(),
            None => {
                self.unlocking = None;
                return;
            }
        };
        let poll = match polled {
            Ok(poll) => poll,
            Err(error) => {
                if is_transport_error(&error) {
                    self.unlocking = None;
                    self.disconnect();
                }
                return;
            }
        };
        if let Some(flow) = &mut self.unlocking {
            flow.counter = poll.counter;
        }
        self.emit(
            "device://unlock",
            &UnlockProgress {
                unlocked: poll.unlocked,
                in_progress: poll.in_progress,
                counter: poll.counter,
                keys,
            },
        );
        if poll.unlocked {
            self.unlocking = None;
            if let Some(conn) = &mut self.conn {
                conn.unlocked = true;
            }
            self.next_matrix = now;
            let status = self.connected_status(true);
            self.set_status(status);
            self.emit_current_layer();
        }
    }

    fn cancel_unlock(&mut self) -> Result<(), String> {
        let Some(flow) = self.unlocking.take() else {
            return Ok(());
        };
        self.emit("device://unlock", &flow.cancelled());
        let mut status = self.connected_status(false);
        status.message =
            Some("Unlock cancelled — replug the keyboard to make it type again".to_string());
        self.set_status(status);
        Ok(())
    }

    fn run_ops(&mut self, ops: &[PlanOp], backup: bool) -> RunOutcome {
        let dir = self.dir.clone();
        let app = self.app.clone();
        let Some(conn) = self.conn.as_mut() else {
            return RunOutcome {
                report: error_report("Keyboard is not connected".to_string()),
                lost: false,
            };
        };
        let outcome = apply::run_plan(
            &mut conn.client,
            &mut conn.snapshot,
            ops,
            backup.then_some(dir.as_path()),
            &mut |event: ApplyProgress| {
                let _ = app.emit("apply://progress", &event);
            },
        );
        if let Some(conn) = &self.conn {
            self.emit("device://snapshot", &conn.snapshot);
        }
        self.engine.reset();
        self.last_layer = None;
        self.emit_current_layer();
        self.prune_profile();
        outcome
    }

    fn apply_changes(&mut self, device_uid: &str, changes: &[Change], backup: bool) -> RunOutcome {
        if self.unlocking.is_some() {
            return RunOutcome {
                report: error_report("Unlock in progress".to_string()),
                lost: false,
            };
        }
        let plan = match &self.conn {
            Some(conn) => match apply::ensure_device(&conn.snapshot, device_uid) {
                Err(message) => {
                    return RunOutcome {
                        report: error_report(message),
                        lost: false,
                    }
                }
                Ok(()) => apply::plan_changes(changes, &conn.snapshot, conn.unlocked),
            },
            None => {
                return RunOutcome {
                    report: error_report("Keyboard is not connected".to_string()),
                    lost: false,
                }
            }
        };
        match plan {
            Err(errors) => RunOutcome {
                report: ApplyReport {
                    applied: 0,
                    verified: false,
                    backup_path: None,
                    errors,
                },
                lost: false,
            },
            Ok(ops) => self.run_ops(&ops, backup),
        }
    }

    fn reboot_bootloader(&mut self) -> Result<RebootReport, String> {
        let backup = {
            let Some(conn) = self.conn.as_mut() else {
                return Err("Keyboard is not connected".to_string());
            };
            apply::reboot_to_bootloader(&mut conn.client, &self.dir, &conn.snapshot, conn.unlocked)?
        };
        self.disconnect_with_message(Some(
            "Rebooted to bootloader — run firmware/flash.sh".to_string(),
        ));
        self.next_search = Instant::now() + SEARCH_INTERVAL;
        Ok(RebootReport {
            backup_path: backup.to_string_lossy().into_owned(),
        })
    }

    fn export_vil(&self, path: &Path) -> Result<(), String> {
        let Some(conn) = &self.conn else {
            return Err("Keyboard is not connected".to_string());
        };
        let text = vil::to_vil(&conn.snapshot, &vil::VilExtras::default());
        std::fs::write(path, text).map_err(|error| error.to_string())
    }

    fn import_vil(&mut self, path: &Path) -> RunOutcome {
        if self.unlocking.is_some() {
            return RunOutcome {
                report: error_report("Unlock in progress".to_string()),
                lost: false,
            };
        }
        let Some(conn) = &self.conn else {
            return RunOutcome {
                report: error_report("Keyboard is not connected".to_string()),
                lost: false,
            };
        };
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                return RunOutcome {
                    report: error_report(format!("read backup: {error}")),
                    lost: false,
                }
            }
        };
        let data = match vil::from_vil(&text) {
            Ok(data) => data,
            Err(error) => {
                return RunOutcome {
                    report: error_report(error.to_string()),
                    lost: false,
                }
            }
        };
        if vil::uid_from_hex(&conn.snapshot.uid) != data.uid {
            return RunOutcome {
                report: error_report("This backup is for a different keyboard".to_string()),
                lost: false,
            };
        }
        let plan = apply::plan_import(&data, &conn.snapshot, conn.unlocked);
        match plan {
            Err(errors) => RunOutcome {
                report: ApplyReport {
                    applied: 0,
                    verified: false,
                    backup_path: None,
                    errors,
                },
                lost: false,
            },
            Ok(ops) => self.run_ops(&ops, true),
        }
    }

    fn handle(&mut self, request: Request) {
        match request {
            Request::Status(reply) => {
                let _ = reply.send(self.status.clone());
            }
            Request::Snapshot(reply) => {
                let _ = reply.send(self.conn.as_ref().map(|conn| conn.snapshot.clone()));
            }
            Request::Refresh(reply) => {
                let Some(conn) = self.conn.as_mut() else {
                    let _ = reply.send(Err("Keyboard is not connected".to_string()));
                    return;
                };
                if self.unlocking.is_some() {
                    let _ = reply.send(Err("Unlock in progress".to_string()));
                    return;
                }
                let name = conn.name.clone();
                match read_snapshot(&mut conn.client, &name) {
                    Ok(snapshot) => {
                        let result = snapshot.clone();
                        if let Some(conn) = &mut self.conn {
                            conn.snapshot = snapshot;
                        }
                        self.engine.reset();
                        self.last_keys.clear();
                        self.last_layer = None;
                        if let Some(conn) = &self.conn {
                            self.emit("device://snapshot", &conn.snapshot);
                        }
                        self.emit_current_layer();
                        self.prune_profile();
                        let _ = reply.send(Ok(result));
                    }
                    Err(error) => {
                        let lost = is_transport_error(&error);
                        let _ = reply.send(Err(error.to_string()));
                        if lost {
                            self.disconnect();
                        }
                    }
                }
            }
            Request::LayerState(reply) => {
                let firmware = self.unlocking.is_none()
                    && self.conn.as_ref().is_some_and(|conn| conn.padlet_firmware);
                let state = if self.unlocking.is_some() {
                    self.last_layer
                        .unwrap_or_else(|| layer::firmware_state(0, 0))
                } else if firmware {
                    self.refresh_firmware_layer()
                        .or(self.last_layer)
                        .unwrap_or_else(|| layer::firmware_state(0, 0))
                } else {
                    self.engine.state()
                };
                let _ = reply.send(state);
            }
            Request::ResetLayer(reply) => {
                let firmware = self.unlocking.is_none()
                    && self.conn.as_ref().is_some_and(|conn| conn.padlet_firmware);
                if self.unlocking.is_some() {
                    let _ = reply.send(
                        self.last_layer
                            .unwrap_or_else(|| layer::firmware_state(0, 0)),
                    );
                } else if firmware {
                    let state = self
                        .refresh_firmware_layer()
                        .or(self.last_layer)
                        .unwrap_or_else(|| layer::firmware_state(0, 0));
                    let _ = reply.send(state);
                } else {
                    self.engine.reset();
                    self.last_layer = None;
                    let state = self.engine.state();
                    self.last_layer = Some(state);
                    self.emit("device://layer", &state);
                    let _ = reply.send(state);
                }
            }
            Request::Unlock(reply) => {
                let result = self.start_unlock();
                let _ = reply.send(result);
            }
            Request::UnlockCancel(reply) => {
                let result = self.cancel_unlock();
                let _ = reply.send(result);
            }
            Request::Apply {
                device_uid,
                changes,
                backup,
                reply,
            } => {
                let outcome = self.apply_changes(&device_uid, &changes, backup);
                let lost = outcome.lost;
                let _ = reply.send(outcome.report);
                if lost {
                    self.disconnect();
                }
            }
            Request::ExportVil { path, reply } => {
                let _ = reply.send(self.export_vil(&path));
            }
            Request::ImportVil { path, reply } => {
                let outcome = self.import_vil(&path);
                let lost = outcome.lost;
                let _ = reply.send(outcome.report);
                if lost {
                    self.disconnect();
                }
            }
            Request::RebootBootloader(reply) => {
                let _ = reply.send(self.reboot_bootloader());
            }
            Request::Profile(reply) => {
                let needs_profile = match (&self.conn, &self.profile) {
                    (Some(conn), Some(profile)) => {
                        profile.device_uid.as_deref() != Some(conn.snapshot.uid.as_str())
                    }
                    (Some(_), None) => true,
                    (None, _) => false,
                };
                if needs_profile {
                    self.adopt_profile();
                }
                let profile = if self.conn.is_some() {
                    self.profile.clone().unwrap_or_default()
                } else {
                    Profile::default()
                };
                let _ = reply.send(profile);
            }
            Request::SaveProfile { profile, reply } => {
                let Some(conn) = &self.conn else {
                    let _ = reply.send(Err("No keyboard connected".to_string()));
                    return;
                };
                let uid = conn.snapshot.uid.clone();
                let layer_count = conn.snapshot.layer_count;
                let mut profile = profile;
                profile::normalize(&mut profile, layer_count);
                profile::prune(&mut profile, &conn.snapshot);
                match profile::save_for(&self.dir, &uid, &profile) {
                    Ok(()) => {
                        self.profile = Some(profile.clone());
                        self.emit("profile://changed", &profile);
                        let _ = reply.send(Ok(profile));
                    }
                    Err(error) => {
                        let _ = reply.send(Err(error.to_string()));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vial::mock::MockDevice;

    #[test]
    fn press_transitions_report_only_new_keys() {
        assert_eq!(newly_pressed(&[(0, 0)], &[]), vec![(0, 0)]);
        assert!(newly_pressed(&[(0, 0)], &[(0, 0)]).is_empty());
        assert_eq!(newly_pressed(&[(0, 1)], &[(0, 0)]), vec![(0, 1)]);
        assert_eq!(newly_pressed(&[(0, 0), (1, 2)], &[(0, 0)]), vec![(1, 2)]);
        assert!(newly_pressed(&[], &[(0, 0)]).is_empty());
        assert_eq!(newly_pressed(&[(2, 1), (0, 3)], &[(0, 3)]), vec![(2, 1)]);
    }

    #[test]
    fn heartbeat_notices_unlock_performed_elsewhere() {
        let mut client = VialClient::new(MockDevice::padlet());
        let status = client.unlock_status().unwrap();
        assert!(!heartbeat_unlocked(false, &status));

        client.transport_mut().unlocked = true;
        let status = client.unlock_status().unwrap();
        assert!(heartbeat_unlocked(false, &status));
        assert!(!heartbeat_unlocked(true, &status));
    }

    #[test]
    fn unlock_interval_exceeds_firmware_window() {
        assert!(UNLOCK_INTERVAL > Duration::from_millis(100));
        assert!(UNLOCK_INTERVAL >= Duration::from_millis(150));
    }

    #[test]
    fn unlocking_skips_heartbeat_and_matrix() {
        let now = Instant::now();
        let due = now;
        assert_eq!(
            tick_action(true, true, false, now, due, due, due, due),
            TickAction::PollUnlock
        );
        assert_eq!(
            tick_action(true, true, true, now, due, due, due, due),
            TickAction::PollUnlock
        );
        let later = now + Duration::from_millis(10);
        assert_eq!(
            tick_action(true, true, false, now, due, later, due, due),
            TickAction::Idle
        );
    }

    #[test]
    fn cancel_returns_to_locked_heartbeat_not_unlock_poll() {
        let now = Instant::now();
        assert_eq!(
            tick_action(true, false, false, now, now, now, now, now),
            TickAction::Heartbeat
        );
    }

    #[test]
    fn cancel_consumes_the_unlock_flow() {
        let flow = UnlockFlow {
            keys: vec![(0, 1)],
            counter: 37,
        };
        assert_eq!(
            flow.cancelled(),
            UnlockProgress {
                unlocked: false,
                in_progress: false,
                counter: 37,
                keys: vec![(0, 1)],
            }
        );
    }

    #[test]
    fn unlocked_polls_matrix() {
        let now = Instant::now();
        assert_eq!(
            tick_action(true, false, true, now, now, now, now, now),
            TickAction::PollMatrix
        );
    }
}
