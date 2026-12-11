use super::*;

#[test]
fn an_older_settings_file_gives_a_heads_up_ten_minutes_before() {
    let old: Settings = serde_json::from_str(r#"{"setupComplete": true, "voice": "Samantha"}"#).unwrap();
    assert_eq!(old.heads_up_minutes, 10);
    let off: Settings = serde_json::from_str(r#"{"headsUpMinutes": 0}"#).unwrap();
    assert_eq!(off.heads_up_minutes, 0, "off stays off");
}

#[test]
fn a_single_assistant_file_becomes_keeper_one() {
    // LES-039: the exact v0.2 file shape; nothing is lost, and it is never written back in the old shape.
    let s: Settings = serde_json::from_str(r#"{"setupComplete":true,"assistantName":"Kofi","graphId":"umoja-desk-x","nodeHome":"/n","brain":"claude","voice":"Bahh","skin":"puppy","alwaysListening":false}"#).unwrap();
    let mut s = s;
    s.migrate();
    let k = s.active().unwrap();
    assert_eq!((k.name.as_str(), k.graph_id.as_str(), k.brain.as_str(), k.skin.as_str(), k.role.as_str()), ("Kofi", "umoja-desk-x", "claude", "puppy", "system"));
    assert_eq!((k.soul.as_str(), k.wearables.len()), ("steady", 2));
    assert_eq!(s.voice, "Bahh");
    assert!(s.wake_word && s.auto_update && !s.agent_actions);
    assert_eq!(s.talk_shortcut, "Alt+Space");
    let saved = serde_json::to_string(&s).unwrap();
    assert!(!saved.contains("assistantName") && saved.contains("\"keepers\""));
}

#[test]
fn a_v03_keeper_with_a_domain_reads_as_a_role() {
    let k: KeeperProfile = serde_json::from_str(r#"{"id":"keeper-2","name":"Pup","skin":"puppy","domain":"companion","graphId":"g","brain":"reflex"}"#).unwrap();
    assert_eq!((k.role.as_str(), k.soul.as_str(), k.wearables.len()), ("companion", "steady", 2));
}

#[test]
fn a_fresh_install_has_no_keeper_until_setup() {
    let mut s = Settings::default();
    s.migrate();
    assert!(s.keepers.is_empty() && s.active().is_none());
}

#[test]
fn connectors_are_off_in_an_older_file_and_left_out_when_none() {
    let old: Settings = serde_json::from_str(r#"{"setupComplete": true}"#).unwrap();
    assert!(old.connectors.is_empty());
    assert!(!serde_json::to_string(&old).unwrap().contains("connectors"));
    let on: Settings = serde_json::from_str(r#"{"connectors": ["google-calendar"]}"#).unwrap();
    assert_eq!(on.connectors, ["google-calendar"]);
}

// FIX-0092: a settings file that can't be read is kept aside, never overwritten; a missing one is
// a first run. Each test has its own folder (no KEEPER_HOME).
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("keeper-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn aside_in(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(super::SET_ASIDE_PREFIX)).collect()
}

#[test]
fn a_missing_file_is_a_first_run_and_nothing_is_set_aside() {
    let dir = scratch("missing");
    let s = Settings::load_from(&dir.join("settings.json"));
    assert!(!s.setup_complete);
    assert!(aside_in(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_file_is_kept_aside_with_every_byte() {
    for (name, bytes) in [("garbage", &b"{not json"[..]), ("empty", &b""[..]), ("wrong-type", &br#"{"setupComplete":true,"wakeWord":"yes","keepers":[{"name":"Maya"}]}"#[..])] {
        let dir = scratch(name);
        let file = dir.join("settings.json");
        std::fs::write(&file, bytes).unwrap();
        let s = Settings::load_from(&file);
        assert!(!s.setup_complete, "{name}: defaults");
        assert!(!file.exists(), "{name}: moved, so a save can't overwrite it");
        let aside = aside_in(&dir);
        assert_eq!(aside.len(), 1, "{name}");
        assert_eq!(std::fs::read(&aside[0]).unwrap(), bytes, "{name}: kept whole");
        // A second damaged file in the same second is kept beside the first, never onto it.
        std::fs::write(&file, b"second").unwrap();
        Settings::load_from(&file);
        let mut kept: Vec<Vec<u8>> = aside_in(&dir).iter().map(|p| std::fs::read(p).unwrap()).collect();
        kept.sort();
        let mut want = vec![bytes.to_vec(), b"second".to_vec()];
        want.sort();
        assert_eq!(kept, want, "{name}: both kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn unknown_and_missing_fields_still_load() {
    let dir = scratch("newer");
    let file = dir.join("settings.json");
    std::fs::write(&file, br#"{"setupComplete":true,"aFieldFromANewerKeeper":1}"#).unwrap();
    assert!(Settings::load_from(&file).setup_complete);
    assert!(file.exists() && aside_in(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_private_file_is_owner_only_from_the_start() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("private");
    let file = dir.join("nested").join("x.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file.with_extension("tmp"), b"left by a crash").unwrap();
    crate::kernel::paths::write_private(&file, b"{}").unwrap();
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read(&file).unwrap(), b"{}");
    let _ = std::fs::remove_dir_all(&dir);
}
