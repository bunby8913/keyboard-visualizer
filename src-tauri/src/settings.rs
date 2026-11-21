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
        *self.0.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    pub fn set(&self, settings: Settings) -> Settings {
        let mut guard = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        std::mem::replace(&mut *guard, settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!(settings.clamped(), settings);
    }

    #[test]
    fn clamping_bounds_every_value() {
        let low = Settings {
            key_text_scale: 0.1,
            hud_text_scale: 0.2,
            hud_key_size: 10,
        }
        .clamped();
        assert_eq!(low.key_text_scale, 0.8);
        assert_eq!(low.hud_text_scale, 0.8);
        assert_eq!(low.hud_key_size, 40);

        let high = Settings {
            key_text_scale: 4.0,
            hud_text_scale: 9.0,
            hud_key_size: 500,
        }
        .clamped();
        assert_eq!(high.key_text_scale, 2.0);
        assert_eq!(high.hud_text_scale, 2.0);
        assert_eq!(high.hud_key_size, 96);

        let invalid = Settings {
            key_text_scale: f32::NAN,
            hud_text_scale: f32::INFINITY,
            hud_key_size: 54,
        }
        .clamped();
        assert_eq!(invalid.key_text_scale, 1.0);
        assert_eq!(invalid.hud_text_scale, 1.0);
    }

    #[test]
    fn missing_or_corrupt_files_use_defaults() {
        let dir = temp_dir("corrupt");
        assert_eq!(load(&dir), Settings::default());

        fs::write(dir.join(SETTINGS_FILE), "{not json").unwrap();
        assert_eq!(load(&dir), Settings::default());

        fs::write(dir.join(SETTINGS_FILE), r#"{"keyTextScale": 9}"#).unwrap();
        assert_eq!(load(&dir), Settings::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_dir("round-trip");
        let settings = Settings {
            key_text_scale: 1.3,
            hud_text_scale: 1.6,
            hud_key_size: 72,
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
        };
        assert_eq!(state.set(next), Settings::default());
        assert_eq!(state.get(), next);
    }
}
