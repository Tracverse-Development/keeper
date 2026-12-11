use super::commands::rows;
use super::status::{login_from, servers_from, Login, Server};
use super::*;

/// The switched-on list is process-wide: tests that change it run one at a time.
pub(super) static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

const LIST: &str = "Checking MCP server health…\n\n\
my-notes: node /Users/someone/notes-server.js - ✔ Connected\n\
claude.ai Gmail: https://gmail.example/mcp - ✔ Connected\n\
claude.ai Google Calendar: https://calendar.example/mcp - ✔ Connected\n\
claude.ai Canva: https://canva.example/mcp - ! Needs authentication\n\
claude.ai Broken: https://broken.example/mcp - ✗ Failed to connect\n";

#[test]
fn the_list_keeps_names_and_states_never_addresses() {
    let servers = servers_from(LIST);
    assert_eq!(servers.len(), 5);
    assert_eq!(servers[0], Server { name: "my-notes".into(), from_claude_ai: false, state: "connected" });
    assert_eq!(servers[2], Server { name: "Google Calendar".into(), from_claude_ai: true, state: "connected" });
    assert_eq!(servers[3].state, "needs-sign-in");
    assert_eq!(servers[4].state, "failed");
    let kept = format!("{servers:?}");
    assert!(!kept.contains("https://") && !kept.contains("/Users/"), "{kept}");
}

#[test]
fn only_a_claude_account_login_can_use_connectors() {
    assert_eq!(login_from(r#"{"loggedIn":true,"authMethod":"claude.ai","email":"someone@example.com"}"#), Login::ClaudeAccount);
    assert_eq!(login_from(r#"{"loggedIn":true,"authMethod":"api_key"}"#), Login::NotClaudeAccount);
    assert_eq!(login_from(r#"{"loggedIn":false}"#), Login::SignedOut);
    assert_eq!(login_from("not json"), Login::SignedOut);
}

#[test]
fn tool_names_follow_claude_codes_spelling() {
    assert_eq!(tool_prefix("Google Calendar"), "mcp__claude_ai_Google_Calendar");
    assert_eq!(Server { name: "my-notes".into(), from_claude_ai: false, state: "connected" }.prefix(), "mcp__my_notes");
}

#[test]
fn connectors_are_off_until_switched_on_and_never_on_acting_turns() {
    let _one = SERIAL.lock().unwrap();
    remember(&[]);
    assert!(for_turn("assistant", false).is_none(), "off by default");
    remember(&["google-calendar".into()]);
    assert!(for_turn("assistant", false).is_some());
    assert!(for_turn("assistant", true).is_none(), "an acting turn has every permission: no connectors");
    assert!(for_turn("system", false).is_none(), "a mode the connector doesn't name");
    assert!(for_turn("companion", false).is_none());
    remember(&[]);
}

#[test]
fn a_calendar_turn_may_only_read_and_sees_no_other_service() {
    let _one = SERIAL.lock().unwrap();
    remember(&["google-calendar".into()]);
    if let Ok(mut known) = status::KNOWN.write() {
        *known = servers_from(LIST);
    }
    let args = for_turn("assistant", false).unwrap().args("Bash Edit");
    let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone()).unwrap();
    let allowed = after("--allowedTools");
    assert!(allowed.split(' ').all(|t| t.starts_with("mcp__claude_ai_Google_Calendar__")), "{allowed}");
    assert!(allowed.contains("__list_events"));
    for write in ["create_event", "update_event", "delete_event", "respond_to_event"] {
        assert!(!allowed.contains(write), "{write} must not be allowed");
    }
    let hidden = after("--disallowedTools");
    assert!(hidden.contains("Bash Edit"));
    assert!(hidden.contains("mcp__claude_ai_Google_Calendar__delete_event"));
    assert!(hidden.contains("mcp__claude_ai_Gmail") && hidden.contains("mcp__claude_ai_Canva") && hidden.contains("mcp__my_notes"));
    assert!(!hidden.split(' ').any(|t| t == "mcp__claude_ai_Google_Calendar"), "the service in use is not hidden whole");
    assert_eq!(after("--tools"), "", "no built-in tools");
    assert!(after("--append-system-prompt").contains("READ"));
    if let Ok(mut known) = status::KNOWN.write() {
        known.clear();
    }
    remember(&[]);
}

#[test]
fn the_macs_calendar_steps_aside_only_for_claude_with_the_connector_on() {
    let _one = SERIAL.lock().unwrap();
    remember(&["google-calendar".into()]);
    assert!(steps_aside("assistant", "claude", "upcoming"));
    assert!(!steps_aside("assistant", "reflex", "upcoming"), "the built-in mind can't reach Google");
    assert!(!steps_aside("assistant", "claude", "remind"));
    remember(&[]);
    assert!(!steps_aside("assistant", "claude", "upcoming"));
}

#[test]
fn settings_lists_keepers_services_first_then_the_rest_of_the_account() {
    let rows = rows(&servers_from(LIST), &["google-calendar".into()]);
    assert_eq!(rows[0].name, "Google Calendar");
    assert_eq!((rows[0].id, rows[0].state, rows[0].on), (Some("google-calendar"), "connected", true));
    let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Google Calendar", "Gmail", "Canva", "Broken"], "the person's own servers are not listed");
    assert_eq!((rows[1].id, rows[1].on), (Some("gmail"), false), "Gmail is Keeper's, switched off");
    assert!(rows[2].id.is_none());
    let none = super::commands::rows(&[], &[]);
    assert_eq!(none[0].state, "not-connected");
}

fn turn(job: &str, may_act: bool) -> crate::brain::Context {
    crate::brain::Context { said: "what's on my calendar this week?".into(), assistant_name: "Nova".into(), identity: String::new(), facts: vec![], recent: vec![], elsewhere: vec![], now_local: "Thursday".into(), may_act, visual: true, guard: None, can_act: may_act, job: job.into(), feelings: None, style: String::new(), attached: None, page: None }
}

#[test]
fn the_engine_keeps_every_server_off_unless_a_connector_is_on_for_the_turn() {
    let _one = SERIAL.lock().unwrap();
    use crate::brain::engines::claude::args;
    remember(&[]);
    let off = args(&turn("assistant", false), "");
    assert!(off.iter().any(|a| a == "--strict-mcp-config"));
    assert!(!off.iter().any(|a| a == "--allowedTools"));
    remember(&["google-calendar".into()]);
    let on = args(&turn("assistant", false), "");
    assert!(!on.iter().any(|a| a == "--strict-mcp-config"));
    assert!(on.iter().any(|a| a == "--allowedTools"));
    assert!(!on.iter().any(|a| a == "bypassPermissions"), "a connector turn runs in the default permission mode");
    let acting = args(&turn("assistant", true), "");
    assert!(acting.iter().any(|a| a == "--strict-mcp-config"), "an acting turn never has connectors");
    let tutor = args(&turn("tutor", false), "");
    assert!(tutor.iter().any(|a| a == "--strict-mcp-config"));
    remember(&[]);
}

#[path = "change_tests.rs"]
mod change_tests;
