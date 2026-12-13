use std::fs;
use std::io;
use std::path::Path;
use std::sync::Mutex;

use crate::model::Settings;

const SETTINGS_FILE: &str = "settings.json";

pub fn load(dir: &Path) -> Settings {
    let path = dir.join(SETTINGS_FILE);
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };
    serde_json::from_str::<Settings>(&text)
        .map(Settings::clamped)
        .unwrap_or_default()
}

pub fn save(dir: &Path, settings: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let data =
        serde_json::to_vec_pretty(settings).map_err(|error| io::Error::other(error.to_string()))?;
    fs::write(dir.join(SETTINGS_FILE), data)
}

pub struct SettingsState(Mutex<Settings>);

impl SettingsState {
    pub fn new(settings: Settings) -> Self {
        Self(Mutex::new(settings))
    }

    pub fn get(&self) -> Settings {
        self.0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    pub fn set(&self, settings: Settings) -> Settings {
        let mut guard = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        std::mem::replace(&mut *guard, settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::HudShowMode;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("padlet-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_are_in_range() {
        let settings = Settings::default();
        assert_eq!(settings.key_text_scale, 1.0);
        assert_eq!(settings.hud_text_scale, 1.0);
        assert_eq!(settings.hud_key_size, 54);
        assert!(settings.key_press_animation);
        assert!(!settings.key_sounds);
        assert_eq!(settings.key_sound_volume, 35);
        assert_eq!(settings.hud_show_mode, HudShowMode::Always);
        assert!(settings.hud_apps.is_empty());
        assert_eq!(settings.clone().clamped(), settings);
    }

    #[test]
    fn clamping_bounds_every_value() {
        let low = Settings {
            key_text_scale: 0.1,
            hud_text_scale: 0.2,
            hud_key_size: 10,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(low.key_text_scale, 0.8);
        assert_eq!(low.hud_text_scale, 0.8);
        assert_eq!(low.hud_key_size, 40);

        let high = Settings {
            key_text_scale: 4.0,
            hud_text_scale: 9.0,
            hud_key_size: 500,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(high.key_text_scale, 2.0);
        assert_eq!(high.hud_text_scale, 2.0);
        assert_eq!(high.hud_key_size, 96);

        let invalid = Settings {
            key_text_scale: f32::NAN,
            hud_text_scale: f32::INFINITY,
            hud_key_size: 54,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(invalid.key_text_scale, 1.0);
        assert_eq!(invalid.hud_text_scale, 1.0);

        let muted = Settings {
            key_sound_volume: 0,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(muted.key_sound_volume, 0);
        let loud = Settings {
            key_sounds: true,
            key_sound_volume: 250,
            ..Settings::default()
        }
        .clamped();
        assert!(loud.key_sounds);
        assert_eq!(loud.key_sound_volume, 100);
    }

    #[test]
    fn key_sound_fields_use_camel_case_and_clamp_on_load() {
        let settings = Settings {
            key_sounds: true,
            key_sound_volume: 80,
            ..Settings::default()
        };
        let value = serde_json::to_value(&settings).unwrap();
        assert_eq!(value["keySounds"], true);
        assert_eq!(value["keySoundVolume"], 80);
        let parsed: Settings = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, settings);

        let dir = temp_dir("key-sounds");
        fs::write(
            dir.join(SETTINGS_FILE),
            r#"{"keySounds": true, "keySoundVolume": 250}"#,
        )
        .unwrap();
        let loaded = load(&dir);
        assert!(loaded.key_sounds);
        assert_eq!(loaded.key_sound_volume, 100);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hud_apps_are_normalized() {
        let mut apps = vec![
            "  Blender ".to_string(),
            String::new(),
            "   ".to_string(),
            "blender".to_string(),
            "Godot".to_string(),
            "godot".to_string(),
            format!("  {}  ", "g".repeat(100)),
        ];
        for index in 0..40 {
            apps.push(format!("App {index}"));
        }
        let settings = Settings {
            hud_apps: apps,
            ..Settings::default()
        }
        .clamped();

        assert_eq!(settings.hud_apps[0], "Blender");
        assert_eq!(settings.hud_apps[1], "Godot");
        assert_eq!(settings.hud_apps[2], "g".repeat(64));
        assert_eq!(settings.hud_apps.len(), 32);
    }

    #[test]
    fn missing_or_corrupt_files_use_defaults() {
        let dir = temp_dir("corrupt");
        assert_eq!(load(&dir), Settings::default());

        fs::write(dir.join(SETTINGS_FILE), "{not json").unwrap();
        assert_eq!(load(&dir), Settings::default());

        fs::write(dir.join(SETTINGS_FILE), r#"{"keyTextScale": 9}"#).unwrap();
        let parsed = load(&dir);
        assert_eq!(parsed.key_text_scale, 2.0);
        assert_eq!(parsed.hud_text_scale, 1.0);
        assert_eq!(parsed.hud_key_size, 54);
        assert!(parsed.key_press_animation);
        assert!(!parsed.key_sounds);
        assert_eq!(parsed.key_sound_volume, 35);
        assert_eq!(parsed.hud_show_mode, HudShowMode::Always);
        assert!(parsed.hud_apps.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_format_file_keeps_known_values_and_new_defaults() {
        let dir = temp_dir("old-format");
        fs::write(
            dir.join(SETTINGS_FILE),
            r#"{"keyTextScale": 1.4, "hudTextScale": 1.2, "hudKeySize": 60}"#,
        )
        .unwrap();
        let parsed = load(&dir);
        assert_eq!(parsed.key_text_scale, 1.4);
        assert_eq!(parsed.hud_text_scale, 1.2);
        assert_eq!(parsed.hud_key_size, 60);
        assert!(parsed.key_press_animation);
        assert!(!parsed.key_sounds);
        assert_eq!(parsed.key_sound_volume, 35);
        assert_eq!(parsed.hud_show_mode, HudShowMode::Always);
        assert!(parsed.hud_apps.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_dir("round-trip");
        let settings = Settings {
            key_text_scale: 1.3,
            hud_text_scale: 1.6,
            hud_key_size: 72,
            key_press_animation: false,
            key_sounds: true,
            key_sound_volume: 80,
            hud_show_mode: HudShowMode::AppVisible,
            hud_apps: vec!["blender".to_string(), "godot".to_string()],
        }
        .clamped();
        save(&dir, &settings).unwrap();
        assert!(dir.join(SETTINGS_FILE).exists());
        assert_eq!(load(&dir), settings);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn managed_state_returns_previous_value() {
        let state = SettingsState::new(Settings::default());
        assert_eq!(state.get(), Settings::default());
        let next = Settings {
            key_text_scale: 1.2,
            hud_text_scale: 1.4,
            hud_key_size: 60,
            ..Settings::default()
        };
        assert_eq!(state.set(next.clone()), Settings::default());
        assert_eq!(state.get(), next);
    }
}
