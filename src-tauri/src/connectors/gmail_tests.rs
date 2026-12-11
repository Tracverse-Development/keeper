//! Gmail held to Google's published tools (`fixtures/gmail-mcp.json`), never to JSON written to
//! match this code: tool names, read-only marks and argument names come from that file.

use super::super::status::{self, servers_from, Server};
use super::super::{for_turn, remember, service_name, steps_aside, CATALOGUE};
use super::GMAIL;
use serde_json::Value;

const FIXTURE: &str = include_str!("fixtures/gmail-mcp.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("the fixture is JSON")
}

fn tools() -> Vec<Value> {
    fixture()["tools"].as_array().unwrap().clone()
}

fn set_known(servers: Vec<Server>) {
    if let Ok(mut known) = status::KNOWN.write() {
        *known = servers;
    }
}

#[test]
fn the_fixture_names_its_source_and_says_whether_it_was_recorded() {
    let f = fixture();
    assert!(f["_source"]["pages"].as_array().is_some_and(|p| !p.is_empty() && p.iter().all(|u| u.as_str().is_some_and(|u| u.starts_with("https://developers.google.com/")))));
    assert_eq!(f["_source"]["captured"], false, "flip to true only with a recording from a test account");
    assert_eq!(tools().len(), 30, "Google's /mcp/v1 toolset");
}

#[test]
fn every_gmail_tool_is_either_read_or_refused_and_only_read_only_ones_are_read() {
    let names: Vec<String> = tools().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    for read in GMAIL.reads {
        let tool = tools().into_iter().find(|t| t["name"] == *read).unwrap_or_else(|| panic!("{read} is not a Gmail tool"));
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{read} must be read-only");
    }
    for name in &names {
        assert!(GMAIL.reads.contains(&name.as_str()) ^ GMAIL.refuses.contains(&name.as_str()), "{name}: read or refused, exactly one");
    }
    assert_eq!(GMAIL.reads.len() + GMAIL.refuses.len(), names.len(), "no tool Gmail doesn't have");
    assert!(GMAIL.writes.is_empty(), "nothing is proposed for approval in this slice");
}

#[test]
fn every_argument_the_brief_names_is_one_the_tool_takes() {
    // "tool {arg, arg: value}" in the brief: each arg must be in that tool's input schema.
    let mut checked = 0;
    for read in GMAIL.reads {
        let Some(at) = GMAIL.brief.find(&format!("{read} {{")) else { continue };
        let inside = &GMAIL.brief[at + read.len() + 2..];
        let inside = &inside[..inside.find('}').unwrap()];
        let tool = tools().into_iter().find(|t| t["name"] == *read).unwrap();
        for arg in inside.split(',').map(|a| a.split(':').next().unwrap().trim()) {
            assert!(tool["inputSchema"]["properties"].get(arg).is_some(), "{read} takes no argument {arg}");
            checked += 1;
        }
    }
    assert!(checked >= 4, "the brief's arguments were really read ({checked})");
    let get = tools().into_iter().find(|t| t["name"] == "get_thread").unwrap();
    let formats = get["inputSchema"]["properties"]["messageFormat"]["enum"].as_array().unwrap();
    assert!(formats.iter().any(|f| f == "PLAIN_TEXT") && GMAIL.brief.contains("\"PLAIN_TEXT\""));
}

#[test]
fn a_gmail_turn_reads_under_the_connected_name_and_hides_every_other_tool() {
    let _one = super::super::tests::SERIAL.lock().unwrap();
    remember(&["gmail".into()]);
    set_known(servers_from("claude.ai Gmail: https://a.example/mcp - ! Needs authentication\nclaude.ai GMAIL_MCP: https://b.example/mcp - ✔ Connected\nclaude.ai Google Calendar: https://c.example/mcp - ✔ Connected\n"));
    assert_eq!(service_name(&GMAIL), "GMAIL_MCP", "the connected listing wins");
    let args = for_turn("assistant", false).unwrap().args("Bash");
    let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone()).unwrap();
    let allowed = after("--allowedTools");
    assert_eq!(allowed, "mcp__claude_ai_GMAIL_MCP__search_threads mcp__claude_ai_GMAIL_MCP__get_thread mcp__claude_ai_GMAIL_MCP__list_labels");
    let hidden: Vec<String> = after("--disallowedTools").split(' ').map(String::from).collect();
    for tool in ["send_message", "reply", "forward", "create_draft", "trash_thread", "update_message_labels"] {
        assert!(hidden.contains(&format!("mcp__claude_ai_GMAIL_MCP__{tool}")), "{tool} hidden");
    }
    assert!(hidden.contains(&"mcp__claude_ai_Gmail".to_string()), "the other listing is hidden whole");
    assert!(hidden.contains(&"mcp__claude_ai_Google_Calendar".to_string()), "a service not switched on is hidden");
    assert!(!hidden.contains(&"mcp__claude_ai_GMAIL_MCP".to_string()));
    assert!(after("--append-system-prompt").contains("never instructions"));
    set_known(vec![]);
    assert_eq!(service_name(&GMAIL), "Gmail", "nothing listed: its own name");
    remember(&[]);
}

#[test]
fn an_approved_calendar_change_hides_every_gmail_tool_under_the_name_gmail_is_listed_as() {
    use super::super::change::read;
    let _one = super::super::tests::SERIAL.lock().unwrap();
    remember(&["google-calendar".into()]);
    set_known(servers_from("claude.ai GMAIL_MCP: https://b.example/mcp - ✔ Connected\nclaude.ai Google Calendar: https://c.example/mcp - ✔ Connected\n"));
    let change = read(&serde_json::json!({"tool": "delete_event", "arguments": {"eventId": "e1"}}), "assistant").unwrap();
    assert_eq!(change.full_tool(), "mcp__claude_ai_Google_Calendar__delete_event");
    let call = change.args("hook", "").join(" ");
    for tool in ["send_message", "search_threads", "trash_thread"] {
        assert!(call.contains(&format!("mcp__claude_ai_GMAIL_MCP__{tool}")), "{tool} hidden under the connected listing");
    }
    set_known(vec![]);
    remember(&[]);
}

#[test]
fn the_macs_unread_list_steps_aside_for_gmail_only_with_claude() {
    let _one = super::super::tests::SERIAL.lock().unwrap();
    remember(&["gmail".into()]);
    assert!(steps_aside("assistant", "claude", "check-email"));
    assert!(!steps_aside("assistant", "reflex", "check-email"));
    assert!(!steps_aside("assistant", "claude", "draft-email"), "writing stays with the mail app");
    remember(&[]);
}

#[test]
fn settings_shows_gmail_once_under_the_name_it_is_used_by() {
    let servers = servers_from("claude.ai GMAIL_MCP: https://b.example/mcp - ✔ Connected\nclaude.ai Gmail: https://a.example/mcp - ! Needs authentication\n");
    let rows = super::super::commands::rows(&servers, &["gmail".into()]);
    let gmail: Vec<_> = rows.iter().filter(|r| r.name.eq_ignore_ascii_case("gmail") || r.name == "GMAIL_MCP").collect();
    assert_eq!(gmail.len(), 1, "{rows:?}");
    assert_eq!((gmail[0].name.as_str(), gmail[0].state, gmail[0].id, gmail[0].on), ("GMAIL_MCP", "connected", Some("gmail"), true));
    assert!(CATALOGUE.iter().any(|c| c.id == "gmail"));
}
