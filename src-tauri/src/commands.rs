use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::device::worker::{Request, WorkerHandle};
use crate::keycode;
use crate::model::{
    Action, ApplyReport, Change, DeviceStatus, KeyEntry, KeycodeInfo, LayerState, OpenWindow,
    OpenWindows, Profile, RebootReport, Settings, Snapshot,
};
use crate::settings::SettingsState;
use crate::window_watch::WindowWatch;

#[tauri::command]
pub async fn get_status(worker: State<'_, WorkerHandle>) -> Result<DeviceStatus, String> {
    worker.ask(Request::Status).await
}

#[tauri::command]
pub async fn get_snapshot(worker: State<'_, WorkerHandle>) -> Result<Option<Snapshot>, String> {
    worker.ask(Request::Snapshot).await
}

#[tauri::command]
pub async fn refresh_snapshot(worker: State<'_, WorkerHandle>) -> Result<Snapshot, String> {
    worker.ask(Request::Refresh).await?
}

#[tauri::command]
pub async fn get_layer_state(worker: State<'_, WorkerHandle>) -> Result<LayerState, String> {
    worker.ask(Request::LayerState).await
}

#[tauri::command]
pub async fn reset_layer_state(worker: State<'_, WorkerHandle>) -> Result<LayerState, String> {
    worker.ask(Request::ResetLayer).await
}

#[tauri::command]
pub async fn unlock_start(worker: State<'_, WorkerHandle>) -> Result<(), String> {
    worker.ask(Request::Unlock).await?
}

#[tauri::command]
pub async fn unlock_cancel(worker: State<'_, WorkerHandle>) -> Result<(), String> {
    worker.ask(Request::UnlockCancel).await?
}

#[tauri::command]
pub async fn apply_changes(
    worker: State<'_, WorkerHandle>,
    device_uid: String,
    changes: Vec<Change>,
    backup: bool,
) -> Result<ApplyReport, String> {
    worker
        .ask(|reply| Request::Apply {
            device_uid,
            changes,
            backup,
            reply,
        })
        .await
}

#[tauri::command]
pub async fn export_vil(worker: State<'_, WorkerHandle>, path: String) -> Result<(), String> {
    worker
        .ask(|reply| Request::ExportVil {
            path: PathBuf::from(path),
            reply,
        })
        .await?
}

#[tauri::command]
pub async fn import_vil(
    worker: State<'_, WorkerHandle>,
    path: String,
) -> Result<ApplyReport, String> {
    worker
        .ask(|reply| Request::ImportVil {
            path: PathBuf::from(path),
            reply,
        })
        .await
}

#[tauri::command]
pub async fn get_settings(state: State<'_, SettingsState>) -> Result<Settings, String> {
    Ok(state.get())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, SettingsState>,
    worker: State<'_, WorkerHandle>,
    watch: State<'_, WindowWatch>,
    settings: Settings,
) -> Result<Settings, String> {
    let settings = settings.clamped();
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?;
    crate::settings::save(&dir, &settings).map_err(|error| error.to_string())?;
    let previous = state.set(settings.clone());
    watch.poke();
    let _ = app.emit("settings://changed", &settings);
    if previous.hud_key_size != settings.hud_key_size {
        if let Ok(Some(snapshot)) = worker.ask(Request::Snapshot).await {
            crate::fit_hud(&app, snapshot.rows, snapshot.cols);
        }
    }
    Ok(settings)
}

#[tauri::command]
pub async fn reboot_bootloader(worker: State<'_, WorkerHandle>) -> Result<RebootReport, String> {
    worker.ask(Request::RebootBootloader).await?
}

#[tauri::command]
pub async fn get_profile(worker: State<'_, WorkerHandle>) -> Result<Profile, String> {
    worker.ask(Request::Profile).await
}

#[tauri::command]
pub async fn save_profile(
    worker: State<'_, WorkerHandle>,
    profile: Profile,
) -> Result<Profile, String> {
    worker
        .ask(|reply| Request::SaveProfile { profile, reply })
        .await?
}

#[tauri::command]
pub async fn encode_action(action: Action) -> Result<KeyEntry, String> {
    keycode::encode(&action)
        .map(keycode::entry)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn keycode_catalog(worker: State<'_, WorkerHandle>) -> Result<Vec<KeycodeInfo>, String> {
    let mut entries = keycode::catalog();
    if let Some(snapshot) = worker.ask(Request::Snapshot).await? {
        for index in 0..snapshot.macro_count {
            entries.push(KeycodeInfo {
                qmk: format!("M{index}"),
                raw: 0x7700 | u16::from(index),
                group: crate::model::KeyGroup::Other,
                aliases: Vec::new(),
            });
        }
        for index in 0..snapshot.tap_dances.len() as u8 {
            entries.push(KeycodeInfo {
                qmk: format!("TD({index})"),
                raw: 0x5700 | u16::from(index),
                group: crate::model::KeyGroup::Other,
                aliases: Vec::new(),
            });
        }
    }
    Ok(entries)
}

#[tauri::command]
pub async fn backups_dir(app: AppHandle) -> Result<String, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?
        .join("backups");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn set_hud_visible(app: AppHandle, visible: bool) -> Result<(), String> {
    let window = app
        .get_webview_window("hud")
        .ok_or_else(|| "HUD window is not available".to_string())?;
    if visible {
        window.show().map_err(|error| error.to_string())
    } else {
        window.hide().map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub async fn list_open_windows(watch: State<'_, WindowWatch>) -> Result<OpenWindows, String> {
    let backend = watch.backend_name().to_string();
    let own_pid = std::process::id();
    let mut seen: Vec<String> = Vec::new();
    let mut windows: Vec<OpenWindow> = Vec::new();
    for window in watch.list().map_err(|error| error.to_string())? {
        if window.pid == own_pid {
            continue;
        }
        let key = window.app_class.to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        windows.push(OpenWindow {
            app_class: window.app_class,
            title: window.title,
        });
    }
    windows.sort_by_key(|window| window.app_class.to_lowercase());
    Ok(OpenWindows { backend, windows })
}
