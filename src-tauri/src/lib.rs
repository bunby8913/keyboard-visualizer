mod apply;
mod audio;
mod commands;
pub mod device;
pub mod keycode;
mod layer;
pub mod model;
mod profile;
mod settings;
pub mod vial;
pub mod vil;
pub mod window_watch;

use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub use device::read_snapshot;

struct TrayState {
    _tray: tauri::tray::TrayIcon,
}

#[derive(Default)]
struct HudFit(Mutex<Option<(u8, u8, u16)>>);

impl HudFit {
    fn should_apply(&self, rows: u8, cols: u8, cell: u16) -> bool {
        let Ok(mut last) = self.0.lock() else {
            return false;
        };
        let key = (rows, cols, cell);
        if *last == Some(key) {
            false
        } else {
            *last = Some(key);
            true
        }
    }
}

fn create_hud(
    app: &AppHandle,
    width: f64,
    height: f64,
    min_width: f64,
    min_height: f64,
    visible: bool,
) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("index.html#/hud".into()))
        .title("Padlet HUD")
        .inner_size(width, height)
        .min_inner_size(min_width, min_height)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true)
        .shadow(false)
        .focused(false)
        .visible(visible)
        .build()?;
    Ok(())
}

fn hud_geometry(rows: u8, cols: u8, cell: u16) -> (f64, f64, f64, f64) {
    let rows = u32::from(rows);
    let cols = u32::from(cols);
    let cell = u32::from(cell);
    let width = f64::from(cols * cell + cols.saturating_sub(1) * 6 + 16);
    let height = f64::from(rows * cell + rows.saturating_sub(1) * 6 + 16 + 26);
    let min_cell = (cell * 2 / 3).max(30);
    let min_width = f64::from(cols * min_cell);
    let min_height = f64::from(rows * min_cell + 42);
    (width, height, min_width, min_height)
}

pub(crate) fn fit_hud(app: &AppHandle, rows: u8, cols: u8) {
    let cell = app.state::<settings::SettingsState>().get().hud_key_size;
    if !app.state::<HudFit>().should_apply(rows, cols, cell) {
        return;
    }

    let (width, height, min_width, min_height) = hud_geometry(rows, cols, cell);
    let handle = app.clone();
    std::thread::spawn(move || {
        let existing = handle.get_webview_window("hud");
        let visible = existing
            .as_ref()
            .and_then(|window| window.is_visible().ok())
            .unwrap_or(true);
        if let Some(window) = existing {
            let _ = window.destroy();
        }
        for _ in 0..40 {
            if handle.get_webview_window("hud").is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        if let Err(error) = create_hud(&handle, width, height, min_width, min_height, visible) {
            eprintln!("fit_hud recreate failed: {error}");
            if let Ok(mut last) = handle.state::<HudFit>().0.lock() {
                *last = None;
            }
        }
    });
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn toggle_hud(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("hud") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            let _ = window.show();
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            app.manage(HudFit::default());

            let dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("padlet"));
            app.manage(settings::SettingsState::new(settings::load(&dir)));
            let cell = app.state::<settings::SettingsState>().get().hud_key_size;

            let (width, height, min_width, min_height) = hud_geometry(4, 4, cell);
            create_hud(app.handle(), width, height, min_width, min_height, true)?;

            app.manage(window_watch::start(app.handle().clone()));

            app.manage(device::worker::start(app.handle().clone()));

            if let Some(main) = app.get_webview_window("main") {
                let window = main.clone();
                main.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                });
            }

            let open = MenuItem::with_id(app, "open", "Open Padlet", true, None::<&str>)?;
            let hud = MenuItem::with_id(app, "hud", "Show/Hide HUD", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &hud, &separator, &quit])?;

            let mut tray = TrayIconBuilder::new()
                .tooltip("Padlet")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main(app),
                    "hud" => toggle_hud(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            app.manage(TrayState {
                _tray: tray.build(app)?,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::get_snapshot,
            commands::refresh_snapshot,
            commands::get_layer_state,
            commands::reset_layer_state,
            commands::unlock_start,
            commands::unlock_cancel,
            commands::apply_changes,
            commands::export_vil,
            commands::import_vil,
            commands::reboot_bootloader,
            commands::get_profile,
            commands::save_profile,
            commands::encode_action,
            commands::keycode_catalog,
            commands::backups_dir,
            commands::set_hud_visible,
            commands::list_open_windows,
            commands::get_settings,
            commands::save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Padlet");
}

#[cfg(test)]
mod tests {
    use super::{hud_geometry, HudFit};

    #[test]
    fn hud_geometry_matches_cell_layout() {
        assert_eq!(hud_geometry(4, 12, 54), (730.0, 276.0, 432.0, 186.0));
        assert_eq!(hud_geometry(4, 4, 54), (250.0, 276.0, 144.0, 186.0));
    }

    #[test]
    fn hud_geometry_uses_custom_cell_size() {
        assert_eq!(hud_geometry(4, 12, 60), (802.0, 300.0, 480.0, 202.0));
        assert_eq!(hud_geometry(4, 4, 40), (194.0, 220.0, 120.0, 162.0));
    }

    #[test]
    fn hud_fit_memo_includes_cell_size() {
        let fit = HudFit::default();
        assert!(fit.should_apply(4, 12, 54));
        assert!(!fit.should_apply(4, 12, 54));
        assert!(fit.should_apply(4, 12, 60));
        assert!(!fit.should_apply(4, 12, 60));
        assert!(fit.should_apply(4, 4, 60));
    }
}
