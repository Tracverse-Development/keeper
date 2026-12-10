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
