use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

#[cfg(target_os = "linux")]
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(target_os = "linux")]
use std::os::unix::net::UnixStream;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};

#[cfg(target_os = "linux")]
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::model::HudShowMode;
use crate::settings::SettingsState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub app_class: String,
    pub title: String,
    pub pid: u32,
    pub focused: bool,
    pub visible: bool,
}

#[derive(Debug, Clone)]
enum Backend {
    #[cfg(target_os = "linux")]
    Hyprland {
        request_socket: PathBuf,
        event_socket: PathBuf,
    },
    #[cfg(target_os = "linux")]
    X11,
    Unsupported,
}

impl Backend {
    fn windows(&self) -> io::Result<Vec<WindowInfo>> {
        match self {
            #[cfg(target_os = "linux")]
            Backend::Hyprland { request_socket, .. } => hyprland_windows(request_socket),
            #[cfg(target_os = "linux")]
            Backend::X11 => x11_windows(),
            Backend::Unsupported => Ok(Vec::new()),
        }
    }
}

pub struct WindowWatch {
    poke: Sender<()>,
    backend: Backend,
}

impl WindowWatch {
    pub fn poke(&self) {
        let _ = self.poke.send(());
    }

    pub fn backend_name(&self) -> &'static str {
        match &self.backend {
            #[cfg(target_os = "linux")]
            Backend::Hyprland { .. } => "hyprland",
            #[cfg(target_os = "linux")]
            Backend::X11 => "x11",
            Backend::Unsupported => "unsupported",
        }
    }

    pub fn list(&self) -> io::Result<Vec<WindowInfo>> {
        self.backend.windows()
    }
}

pub fn start(app: AppHandle) -> WindowWatch {
    let backend = detect_backend();
    let (poke, rx) = mpsc::channel();
    spawn_event_source(&backend, poke.clone());
    spawn_evaluator(app, rx, backend.clone());
    let _ = poke.send(());
    WindowWatch { poke, backend }
}

fn detect_backend() -> Backend {
    #[cfg(target_os = "linux")]
    {
        if let Some(backend) = detect_hyprland() {
            return backend;
        }
        let has_display = std::env::var_os("DISPLAY").is_some();
        let has_wayland_display = std::env::var_os("WAYLAND_DISPLAY").is_some();
        if has_display && !has_wayland_display && command_exists("xprop") {
            return Backend::X11;
        }
    }
    Backend::Unsupported
}

#[cfg(target_os = "linux")]
fn detect_hyprland() -> Option<Backend> {
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    if signature.is_empty() {
        return None;
    }

    let mut dirs = Vec::new();
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
        dirs.push(PathBuf::from(runtime).join("hypr").join(&signature));
    }
    dirs.push(PathBuf::from("/tmp/hypr").join(&signature));

    for dir in dirs {
        let request_socket = dir.join(".socket.sock");
        if request_socket.exists() {
            return Some(Backend::Hyprland {
                request_socket,
                event_socket: dir.join(".socket2.sock"),
            });
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn command_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

fn spawn_event_source(backend: &Backend, poke: Sender<()>) {
    #[cfg(target_os = "linux")]
    match backend {
        Backend::Hyprland { event_socket, .. } => {
            let event_socket = event_socket.clone();
            thread::spawn(move || hyprland_events(event_socket, poke));
        }
        Backend::X11 => {
            thread::spawn(move || x11_events(poke));
        }
        Backend::Unsupported => {}
    }

    #[cfg(not(target_os = "linux"))]
    let _ = (backend, poke);
}

fn spawn_evaluator(app: AppHandle, rx: Receiver<()>, backend: Backend) {
    thread::spawn(move || {
        let own_pid = std::process::id();
        let mut last: Option<bool> = None;
        while rx.recv().is_ok() {
            while rx.try_recv().is_ok() {}

            let settings = app.state::<SettingsState>().get();
            if settings.hud_show_mode == HudShowMode::Always {
                if last == Some(false) {
                    set_hud_visible(&app, true);
                }
                last = None;
                continue;
            }

            let windows = match backend.windows() {
                Ok(windows) => windows,
                Err(error) => {
                    eprintln!("window watch: could not list windows: {error}");
                    continue;
                }
            };

            let desired = desired_visibility(
                settings.hud_show_mode,
                &settings.hud_apps,
                &windows,
                own_pid,
            );
            if let Some(desired) = desired {
                if last != Some(desired) {
                    set_hud_visible(&app, desired);
                    last = Some(desired);
                }
            }
        }
    });
}

fn set_hud_visible(app: &AppHandle, visible: bool) {
    let Some(window) = app.get_webview_window("hud") else {
        return;
    };
    let result = if visible {
        window.show()
    } else {
        window.hide()
    };
    if let Err(error) = result {
        eprintln!("window watch: could not toggle HUD: {error}");
    }
}

fn matches_app(window: &WindowInfo, apps: &[String]) -> bool {
    let class = window.app_class.to_lowercase();
    apps.iter().any(|app| {
        let app = app.trim();
        !app.is_empty() && class.contains(&app.to_lowercase())
    })
}

pub fn desired_visibility(
    mode: HudShowMode,
    apps: &[String],
    windows: &[WindowInfo],
    own_pid: u32,
) -> Option<bool> {
    match mode {
        HudShowMode::Always => Some(true),
        HudShowMode::AppFocused => match windows.iter().find(|window| window.focused) {
            None => None,
            Some(window) if window.pid == own_pid => None,
            Some(window) => Some(matches_app(window, apps)),
        },
        HudShowMode::AppVisible => Some(
            windows
                .iter()
                .filter(|window| window.pid != own_pid && window.visible)
                .any(|window| matches_app(window, apps)),
        ),
    }
}

#[cfg(target_os = "linux")]
fn hyprland_events(event_socket: PathBuf, poke: Sender<()>) {
    const WATCHED: &[&str] = &[
        "activewindowv2",
        "workspacev2",
        "focusedmonv2",
        "openwindow",
        "closewindow",
        "movewindowv2",
        "activespecial",
        "changefloatingmode",
        "fullscreen",
    ];

    loop {
        match UnixStream::connect(&event_socket) {
            Ok(stream) => {
                let reader = BufReader::new(stream);
                for line in reader.lines() {
                    let Ok(line) = line else {
                        break;
                    };
                    let event = line.split(">>").next().unwrap_or_default();
                    if WATCHED.contains(&event) {
                        let _ = poke.send(());
                    }
                }
            }
            Err(error) => {
                eprintln!("window watch: hyprland event socket: {error}");
            }
        }
        thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(target_os = "linux")]
fn x11_events(poke: Sender<()>) {
    loop {
        match Command::new("xprop")
            .args(["-spy", "-root", "_NET_ACTIVE_WINDOW"])
            .stdout(Stdio::piped())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines() {
                        if line.is_err() {
                            break;
                        }
                        let _ = poke.send(());
                    }
                }
                let _ = child.wait();
            }
            Err(error) => {
                eprintln!("window watch: xprop spy: {error}");
            }
        }
        thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(target_os = "linux")]
fn hyprland_windows(request_socket: &Path) -> io::Result<Vec<WindowInfo>> {
    let clients = hyprland_request(request_socket, "j/clients")?;
    let monitors = hyprland_request(request_socket, "j/monitors")?;
    parse_hyprland_clients(&clients, &monitors)
}

#[cfg(target_os = "linux")]
fn hyprland_request(socket: &Path, request: &str) -> io::Result<String> {
    let mut stream = UnixStream::connect(socket)?;
    stream.write_all(request.as_bytes())?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}

#[cfg(target_os = "linux")]
fn parse_hyprland_clients(clients_json: &str, monitors_json: &str) -> io::Result<Vec<WindowInfo>> {
    let clients: Vec<Value> = serde_json::from_str(clients_json)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let monitors: Vec<Value> = serde_json::from_str(monitors_json).unwrap_or_default();

    let mut visible_workspace_names: Vec<String> = Vec::new();
    let mut active_workspace_ids: Vec<i64> = Vec::new();
    for monitor in &monitors {
        if let Some(name) = monitor
            .pointer("/activeWorkspace/name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
        {
            visible_workspace_names.push(name.to_string());
        }
        if let Some(id) = monitor
            .pointer("/activeWorkspace/id")
            .and_then(Value::as_i64)
        {
            active_workspace_ids.push(id);
        }
        if let Some(name) = monitor
            .pointer("/specialWorkspace/name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
        {
            visible_workspace_names.push(name.to_string());
        }
    }

    let mut windows = Vec::new();
    for client in &clients {
        if client.get("mapped").and_then(Value::as_bool) == Some(false) {
            continue;
        }

        let workspace = client.get("workspace");
        let workspace_name = workspace
            .and_then(|workspace| workspace.get("name"))
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty());
        let workspace_id = workspace
            .and_then(|workspace| workspace.get("id"))
            .and_then(Value::as_i64);
        let on_visible_workspace = match workspace_name {
            Some(name) => visible_workspace_names
                .iter()
                .any(|visible| visible == name),
            None => workspace_id
                .map(|id| active_workspace_ids.contains(&id))
                .unwrap_or(false),
        };
        let hidden = client
            .get("hidden")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let visible = !hidden
            && client.get("visible").and_then(Value::as_bool) != Some(false)
            && on_visible_workspace;

        let focused = client.get("focusHistoryID").and_then(Value::as_i64) == Some(0);
        let app_class = client
            .get("class")
            .and_then(Value::as_str)
            .filter(|class| !class.is_empty())
            .or_else(|| client.get("initialClass").and_then(Value::as_str))
            .unwrap_or_default()
            .to_string();
        let title = client
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let pid = client.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;

        windows.push(WindowInfo {
            app_class,
            title,
            pid,
            focused,
            visible,
        });
    }
    Ok(windows)
}

#[cfg(target_os = "linux")]
fn x11_windows() -> io::Result<Vec<WindowInfo>> {
    let root = run_xprop(&["-root", "_NET_ACTIVE_WINDOW"])?;
    let Some(id) = parse_active_window(&root) else {
        return Ok(Vec::new());
    };
    let props = run_xprop(&["-id", &id, "WM_CLASS", "_NET_WM_PID", "WM_NAME"])?;
    Ok(vec![parse_x11_window(&props)])
}

#[cfg(target_os = "linux")]
fn run_xprop(args: &[&str]) -> io::Result<String> {
    let output = Command::new("xprop").args(args).output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "xprop exited with {}",
            output.status
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(target_os = "linux")]
fn parse_active_window(output: &str) -> Option<String> {
    let id = output
        .split_whitespace()
        .find(|token| token.starts_with("0x"))?;
    if id == "0x0" {
        None
    } else {
        Some(id.to_string())
    }
}

#[cfg(target_os = "linux")]
fn parse_x11_window(props: &str) -> WindowInfo {
    let mut app_class = String::new();
    let mut title = String::new();
    let mut pid = 0u32;

    for line in props.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key.starts_with("WM_CLASS") {
            let strings = quoted_strings(value);
            if let Some(second) = strings.get(1) {
                app_class = second.clone();
            } else if let Some(first) = strings.first() {
                app_class = first.clone();
            }
        } else if key.starts_with("_NET_WM_PID") {
            pid = value.trim().parse().unwrap_or(0);
        } else if key.starts_with("WM_NAME") {
            title = quoted_strings(value)
                .first()
                .cloned()
                .unwrap_or_else(|| value.to_string());
        }
    }

    WindowInfo {
        app_class,
        title,
        pid,
        focused: true,
        visible: true,
    }
}

#[cfg(target_os = "linux")]
fn quoted_strings(value: &str) -> Vec<String> {
    value
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(class: &str, pid: u32, focused: bool, visible: bool) -> WindowInfo {
        WindowInfo {
            app_class: class.to_string(),
            title: String::new(),
            pid,
            focused,
            visible,
        }
    }

    fn apps(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    const OWN_PID: u32 = 99;

    #[test]
    fn always_mode_shows() {
        assert_eq!(
            desired_visibility(HudShowMode::Always, &[], &[], OWN_PID),
            Some(true)
        );
    }

    #[test]
    fn focused_mode_matches_focused_app() {
        let windows = vec![
            window("firefox", 10, false, true),
            window("org.godotengine.Godot", 11, true, true),
        ];
        assert_eq!(
            desired_visibility(
                HudShowMode::AppFocused,
                &apps(&["godot"]),
                &windows,
                OWN_PID
            ),
            Some(true)
        );
        assert_eq!(
            desired_visibility(
                HudShowMode::AppFocused,
                &apps(&["blender"]),
                &windows,
                OWN_PID
            ),
            Some(false)
        );
    }

    #[test]
    fn focused_own_window_leaves_hud_alone() {
        let windows = vec![window("padlet", OWN_PID, true, true)];
        assert_eq!(
            desired_visibility(
                HudShowMode::AppFocused,
                &apps(&["padlet"]),
                &windows,
                OWN_PID
            ),
            None
        );
        assert_eq!(
            desired_visibility(
                HudShowMode::AppFocused,
                &apps(&["godot"]),
                &windows,
                OWN_PID
            ),
            None
        );
    }

    #[test]
    fn focused_mode_without_focused_window_leaves_hud_alone() {
        let windows = vec![window("blender", 10, false, true)];
        assert_eq!(
            desired_visibility(
                HudShowMode::AppFocused,
                &apps(&["blender"]),
                &windows,
                OWN_PID
            ),
            None
        );
    }

    #[test]
    fn visible_mode_requires_visible_match() {
        let visible = vec![window("Blender", 10, false, true)];
        assert_eq!(
            desired_visibility(
                HudShowMode::AppVisible,
                &apps(&["blender"]),
                &visible,
                OWN_PID
            ),
            Some(true)
        );

        let hidden = vec![window("Blender", 10, false, false)];
        assert_eq!(
            desired_visibility(
                HudShowMode::AppVisible,
                &apps(&["blender"]),
                &hidden,
                OWN_PID
            ),
            Some(false)
        );
    }

    #[test]
    fn visible_mode_ignores_own_windows() {
        let windows = vec![window("padlet", OWN_PID, true, true)];
        assert_eq!(
            desired_visibility(
                HudShowMode::AppVisible,
                &apps(&["padlet"]),
                &windows,
                OWN_PID
            ),
            Some(false)
        );
    }

    #[test]
    fn matching_is_case_insensitive_substring_of_class() {
        let windows = vec![window("com.example.MyBlender", 10, true, true)];
        assert_eq!(
            desired_visibility(
                HudShowMode::AppFocused,
                &apps(&["BLENDER"]),
                &windows,
                OWN_PID
            ),
            Some(true)
        );
    }

    #[test]
    fn titles_are_not_matched() {
        let mut browser = window("firefox", 10, true, true);
        browser.title = "blender tutorial".to_string();
        assert_eq!(
            desired_visibility(
                HudShowMode::AppFocused,
                &apps(&["blender"]),
                &[browser],
                OWN_PID
            ),
            Some(false)
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_hyprland_clients_with_visible_field() {
        let clients = r#"[
            {"class":"Blender","title":"scene","pid":42,"mapped":true,"focusHistoryID":0,"visible":true,"workspace":{"id":4,"name":"4"},"hidden":false},
            {"class":"","initialClass":"godot","title":"game","pid":43,"mapped":true,"focusHistoryID":1,"visible":true,"workspace":{"id":1,"name":"1"}},
            {"class":"hidden","title":"x","pid":44,"mapped":true,"focusHistoryID":2,"visible":false,"workspace":{"id":4,"name":"4"}},
            {"class":"unmapped","title":"x","pid":45,"mapped":false,"focusHistoryID":3,"visible":true,"workspace":{"id":4,"name":"4"}}
        ]"#;
        let monitors = r#"[{"activeWorkspace":{"id":4,"name":"4"},"specialWorkspace":{"address":"","type":"","name":""}}]"#;

        let windows = parse_hyprland_clients(clients, monitors).unwrap();
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].app_class, "Blender");
        assert_eq!(windows[0].title, "scene");
        assert_eq!(windows[0].pid, 42);
        assert!(windows[0].focused);
        assert!(windows[0].visible);
        assert_eq!(windows[1].app_class, "godot");
        assert!(!windows[1].focused);
        assert!(!windows[1].visible, "non-active workspace is not visible");
        assert!(!windows[2].visible, "visible:false is not visible");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_hyprland_clients_without_visible_field() {
        let clients = r#"[
            {"class":"Blender","title":"scene","pid":42,"mapped":true,"focusHistoryID":0,"workspace":{"id":1,"name":"1"},"hidden":false},
            {"class":"godot","title":"game","pid":43,"mapped":true,"focusHistoryID":1,"workspace":{"id":2,"name":"2"},"hidden":false},
            {"class":"secret","title":"x","pid":44,"mapped":true,"focusHistoryID":2,"workspace":{"id":1,"name":"1"},"hidden":true}
        ]"#;
        let monitors = r#"[{"activeWorkspace":{"id":1,"name":"1"},"specialWorkspace":{"address":"","type":"","name":""}}]"#;

        let windows = parse_hyprland_clients(clients, monitors).unwrap();
        assert_eq!(windows.len(), 3);
        assert!(windows[0].visible);
        assert!(!windows[1].visible);
        assert!(!windows[2].visible, "hidden=true is not visible");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_hyprland_clients_by_workspace_id_without_name() {
        let clients = r#"[
            {"class":"Blender","title":"scene","pid":42,"mapped":true,"focusHistoryID":0,"workspace":{"id":4},"hidden":false},
            {"class":"godot","title":"game","pid":43,"mapped":true,"focusHistoryID":1,"workspace":{"id":1},"hidden":false}
        ]"#;
        let monitors = r#"[{"activeWorkspace":{"id":4,"name":"4"},"specialWorkspace":{"address":"","type":"","name":""}}]"#;

        let windows = parse_hyprland_clients(clients, monitors).unwrap();
        assert!(windows[0].visible);
        assert!(!windows[1].visible);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_hyprland_special_workspace_by_name() {
        let clients = r#"[
            {"class":"Blender","title":"scene","pid":42,"mapped":true,"focusHistoryID":1,"workspace":{"address":"special:magic","type":"special","name":"special:magic"},"hidden":false}
        ]"#;
        let monitors = r#"[{"activeWorkspace":{"id":1,"name":"1"},"specialWorkspace":{"address":"special:magic","type":"special","name":"special:magic"}}]"#;

        let windows = parse_hyprland_clients(clients, monitors).unwrap();
        assert!(windows[0].visible);

        let closed = r#"[{"activeWorkspace":{"id":1,"name":"1"},"specialWorkspace":{"address":"","type":"","name":""}}]"#;
        let windows = parse_hyprland_clients(clients, closed).unwrap();
        assert!(!windows[0].visible);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_x11_properties() {
        let root = "_NET_ACTIVE_WINDOW(WINDOW): window id # 0x3a00007\n";
        assert_eq!(parse_active_window(root), Some("0x3a00007".to_string()));
        assert_eq!(
            parse_active_window("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x0\n"),
            None
        );

        let props = "\
WM_CLASS(STRING) = \"code\", \"Code\"
_NET_WM_PID(CARDINAL) = 1234
WM_NAME(STRING) = \"main.rs\"
";
        let window = parse_x11_window(props);
        assert_eq!(window.app_class, "Code");
        assert_eq!(window.title, "main.rs");
        assert_eq!(window.pid, 1234);
        assert!(window.focused);
        assert!(window.visible);
    }
}
