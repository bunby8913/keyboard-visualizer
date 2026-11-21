use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::{layer_meta, Profile, Snapshot};

const LEGACY_FILE: &str = "profile.json";
const PROFILES_DIR: &str = "profiles";

pub fn profiles_dir(dir: &Path) -> PathBuf {
    dir.join(PROFILES_DIR)
}

fn safe_uid(uid: &str) -> String {
    uid.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn device_path(dir: &Path, uid: &str) -> PathBuf {
    profiles_dir(dir).join(format!("{}.json", safe_uid(uid)))
}

fn read_profile(path: &Path) -> Option<Profile> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn normalize(profile: &mut Profile, layer_count: u8) {
    let target = usize::max(10, layer_count as usize);
    if profile.layers.len() > target {
        profile.layers.truncate(target);
    }
    for index in profile.layers.len()..target {
        profile.layers.push(layer_meta(index));
    }
}

pub fn migrate(dir: &Path) {
    let legacy = dir.join(LEGACY_FILE);
    let Some(profile) = read_profile(&legacy) else {
        return;
    };
    let Some(uid) = profile.device_uid else {
        return;
    };
    let target = device_path(dir, &uid);
    if target.exists() {
        return;
    }
    if fs::create_dir_all(profiles_dir(dir)).is_err() {
        return;
    }
    let _ = fs::rename(&legacy, &target);
}

pub fn load_for(dir: &Path, uid: &str) -> Profile {
    let path = device_path(dir, uid);
    if path.exists() {
        if let Some(mut profile) = read_profile(&path) {
            normalize(&mut profile, 10);
            profile.device_uid = Some(uid.to_string());
            return profile;
        }
        let _ = fs::rename(&path, path.with_extension("json.bad"));
    }
    migrate(dir);
    if let Some(mut profile) = read_profile(&device_path(dir, uid)) {
        normalize(&mut profile, 10);
        profile.device_uid = Some(uid.to_string());
        return profile;
    }
    if let Some(mut profile) = read_profile(&dir.join(LEGACY_FILE)) {
        if profile.device_uid.is_none() {
            normalize(&mut profile, 10);
            profile.device_uid = Some(uid.to_string());
            return profile;
        }
    }
    Profile {
        device_uid: Some(uid.to_string()),
        ..Profile::default()
    }
}

pub fn save_for(dir: &Path, uid: &str, profile: &Profile) -> io::Result<()> {
    fs::create_dir_all(profiles_dir(dir))?;
    let mut stored = profile.clone();
    stored.device_uid = Some(uid.to_string());
    let data =
        serde_json::to_vec_pretty(&stored).map_err(|error| io::Error::other(error.to_string()))?;
    fs::write(device_path(dir, uid), data)
}

fn parse_key_id(id: &str) -> Option<(u8, u8, u8)> {
    let (layer, position) = id.split_once(':')?;
    let (row, col) = position.split_once(',')?;
    Some((layer.parse().ok()?, row.parse().ok()?, col.parse().ok()?))
}

fn raw_at(snapshot: &Snapshot, layer: u8, row: u8, col: u8) -> Option<u16> {
    if layer >= snapshot.layer_count || row >= snapshot.rows || col >= snapshot.cols {
        return None;
    }
    snapshot
        .keymap
        .get(layer as usize)?
        .get(row as usize)?
        .get(col as usize)
        .map(|entry| entry.raw)
}

pub fn prune(profile: &mut Profile, snapshot: &Snapshot) -> bool {
    let mut changed = false;
    if profile.device_uid.as_deref() != Some(snapshot.uid.as_str()) {
        profile.device_uid = Some(snapshot.uid.clone());
        changed = true;
    }
    let before = profile.keys.len();
    profile.keys.retain(|id, meta| match parse_key_id(id) {
        Some((layer, row, col)) => raw_at(snapshot, layer, row, col) == Some(meta.raw),
        None => false,
    });
    changed || profile.keys.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keycode::entry;
    use crate::model::{KeyMeta, Snapshot};

    fn meta(raw: u16) -> KeyMeta {
        KeyMeta {
            label: None,
            icon: None,
            raw,
        }
    }

    fn id(layer: u8, row: u8, col: u8) -> String {
        format!("{layer}:{row},{col}")
    }

    fn snapshot_with(uid: &str) -> Snapshot {
        Snapshot {
            uid: uid.to_string(),
            name: "pad".to_string(),
            via_protocol: 9,
            vial_protocol: 6,
            rows: 2,
            cols: 2,
            layer_count: 2,
            keymap: vec![
                vec![
                    vec![entry(0x0004), entry(0x0005)],
                    vec![entry(0x0006), entry(0x0007)],
                ],
                vec![
                    vec![entry(0x0001), entry(0x0001)],
                    vec![entry(0x0001), entry(0x0001)],
                ],
            ],
            encoders: vec![],
            macro_count: 0,
            macro_buffer_size: 0,
            macros: vec![],
            tap_dances: vec![],
            combos: vec![],
        }
    }

    fn snapshot() -> Snapshot {
        snapshot_with("1032547698badcfe")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("padlet-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_have_ten_colored_layers() {
        let profile = Profile::default();
        assert_eq!(profile.version, 1);
        assert_eq!(profile.layers.len(), 10);
        assert_eq!(profile.layers[0].name, "Base");
        assert_eq!(profile.layers[0].color, "#7c8cff");
        assert_eq!(profile.layers[1].name, "Layer 1");
        assert_eq!(profile.layers[9].color, "#f87171");
        assert!(profile.keys.is_empty());
    }

    #[test]
    fn prune_sets_uid_and_drops_stale_keys() {
        let snapshot = snapshot();
        let mut profile = Profile::default();
        profile.keys.insert(id(0, 0, 0), meta(0x0004));
        profile.keys.insert(id(0, 1, 1), meta(0x0007));
        profile.keys.insert(id(0, 0, 1), meta(0x00FF));
        profile.keys.insert(id(5, 0, 0), meta(0x0004));
        profile.keys.insert("garbage".to_string(), meta(0x0004));
        assert!(prune(&mut profile, &snapshot));
        assert_eq!(profile.device_uid.as_deref(), Some("1032547698badcfe"));
        assert_eq!(profile.keys.len(), 2);
        assert!(profile.keys.contains_key("0:0,0"));
        assert!(profile.keys.contains_key("0:1,1"));
    }

    #[test]
    fn prune_without_changes_is_false() {
        let snapshot = snapshot();
        let mut profile = Profile {
            device_uid: Some(snapshot.uid.clone()),
            ..Profile::default()
        };
        profile.keys.insert(id(0, 0, 0), meta(0x0004));
        assert!(!prune(&mut profile, &snapshot));
    }

    #[test]
    fn migration_moves_legacy_profile_with_uid() {
        let dir = temp_dir("migrate-uid");
        let mut profile = Profile {
            device_uid: Some("24a02dc8933511ee".to_string()),
            ..Profile::default()
        };
        profile.keys.insert(id(0, 0, 0), meta(0x0004));
        let text = serde_json::to_string_pretty(&profile).unwrap();
        fs::write(dir.join(LEGACY_FILE), &text).unwrap();

        migrate(&dir);

        assert!(!dir.join(LEGACY_FILE).exists());
        let target = dir.join(PROFILES_DIR).join("24a02dc8933511ee.json");
        assert_eq!(fs::read_to_string(&target).unwrap(), text);
        assert_eq!(load_for(&dir, "24a02dc8933511ee"), profile);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_keeps_legacy_profile_without_uid_as_template() {
        let dir = temp_dir("migrate-template");
        let mut template = Profile::default();
        template.layers[0].name = "Template".to_string();
        template.keys.insert(id(0, 0, 0), meta(0x0004));
        let text = serde_json::to_string_pretty(&template).unwrap();
        fs::write(dir.join(LEGACY_FILE), &text).unwrap();

        migrate(&dir);

        assert_eq!(fs::read_to_string(dir.join(LEGACY_FILE)).unwrap(), text);
        assert!(!dir.join(PROFILES_DIR).exists());

        let loaded = load_for(&dir, "1032547698badcfe");
        assert_eq!(loaded.device_uid.as_deref(), Some("1032547698badcfe"));
        assert_eq!(loaded.layers[0].name, "Template");
        assert!(loaded.keys.contains_key("0:0,0"));
        assert_eq!(fs::read_to_string(dir.join(LEGACY_FILE)).unwrap(), text);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_one_device_never_touches_another() {
        let dir = temp_dir("isolation");
        let uid_a = "1032547698badcfe";
        let uid_b = "24a02dc8933511ee";

        let mut profile_a = Profile::default();
        profile_a.keys.insert(id(0, 0, 0), meta(0x0004));
        let mut profile_b = Profile::default();
        profile_b.keys.insert(id(0, 1, 1), meta(0x0007));

        save_for(&dir, uid_a, &profile_a).unwrap();
        save_for(&dir, uid_b, &profile_b).unwrap();
        assert_eq!(load_for(&dir, uid_a).keys.len(), 1);
        assert_eq!(load_for(&dir, uid_b).keys.len(), 1);
        assert_eq!(
            load_for(&dir, uid_a).keys.get(&id(0, 0, 0)).unwrap().raw,
            0x0004
        );
        assert_eq!(
            load_for(&dir, uid_b).keys.get(&id(0, 1, 1)).unwrap().raw,
            0x0007
        );

        let mut edited_a = load_for(&dir, uid_a);
        edited_a.keys.remove(&id(0, 0, 0));
        save_for(&dir, uid_a, &edited_a).unwrap();
        assert!(load_for(&dir, uid_a).keys.is_empty());
        assert_eq!(
            load_for(&dir, uid_b).keys.get(&id(0, 1, 1)).unwrap().raw,
            0x0007
        );
        assert!(!dir.join(LEGACY_FILE).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pruning_one_device_leaves_the_other_profile_alone() {
        let dir = temp_dir("prune-isolation");
        let uid_a = "1032547698badcfe";
        let uid_b = "24a02dc8933511ee";
        let mut profile_a = Profile::default();
        profile_a.keys.insert(id(0, 0, 0), meta(0x00FF));
        let mut profile_b = Profile::default();
        profile_b.keys.insert(id(0, 0, 0), meta(0x00FF));
        save_for(&dir, uid_a, &profile_a).unwrap();
        save_for(&dir, uid_b, &profile_b).unwrap();

        let mut loaded_a = load_for(&dir, uid_a);
        assert!(prune(&mut loaded_a, &snapshot_with(uid_a)));
        save_for(&dir, uid_a, &loaded_a).unwrap();

        assert!(load_for(&dir, uid_a).keys.is_empty());
        assert_eq!(load_for(&dir, uid_b).keys.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_device_file_is_backed_up() {
        let dir = temp_dir("corrupt");
        let uid = "1032547698badcfe";
        let profiles = profiles_dir(&dir);
        fs::create_dir_all(&profiles).unwrap();
        let path = profiles.join(format!("{uid}.json"));
        fs::write(&path, "{not json").unwrap();

        let loaded = load_for(&dir, uid);
        assert_eq!(loaded.device_uid.as_deref(), Some(uid));
        assert_eq!(loaded.layers.len(), 10);
        assert!(profiles.join(format!("{uid}.json.bad")).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalized_layers_cover_board_layer_count() {
        let mut profile = Profile::default();
        profile.layers.truncate(3);
        normalize(&mut profile, 12);
        assert_eq!(profile.layers.len(), 12);
        assert_eq!(profile.layers[10].name, "Layer 10");
        normalize(&mut profile, 6);
        assert_eq!(profile.layers.len(), 10);
        normalize(&mut profile, 2);
        assert_eq!(profile.layers.len(), 10);
    }
}
