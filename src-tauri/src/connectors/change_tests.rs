//! Changes to a connected service: what is accepted, what the card shows, and the hook that lets
//! only the approved call through (`connectors::change`).

use serde_json::json;

use super::super::change::{decide, read, Change, MARK};
use super::super::*;
use super::{servers_from, LIST, SERIAL};

const CREATE: &str = "mcp__claude_ai_Google_Calendar__create_event";

fn dentist() -> serde_json::Value {
    json!({"tool": "create_event", "arguments": {"summary": "Dentist", "startTime": "2026-12-15T15:00:00", "endTime": "2026-12-15T16:00:00", "location": "Main St"}, "about": "Dentist"})
}

#[test]
fn only_a_writing_tool_of_a_switched_on_connector_is_read_as_a_change() {
    let _one = SERIAL.lock().unwrap();
    remember(&[]);
    assert!(read(&dentist(), "assistant").is_none(), "the connector is off");
    remember(&["google-calendar".into()]);
    let change = read(&dentist(), "assistant").unwrap();
    assert_eq!((change.service, change.tool, change.full_tool().as_str()), ("Google Calendar", "create_event", CREATE));
    let full = json!({"tool": CREATE, "arguments": {"eventId": "e1"}});
    assert!(read(&full, "assistant").is_some(), "the full name of this service's tool");
    assert!(read(&dentist(), "system").is_none(), "a mode the connector doesn't name");
    for refused in [
        json!({"tool": "list_events", "arguments": {}}),
        json!({"tool": "mcp__claude_ai_Gmail__create_event", "arguments": {}}),
        json!({"tool": "send_email", "arguments": {}}),
        json!({"tool": "create_event", "arguments": "summary=Dentist"}),
        json!({"tool": "create_event", "arguments": {"description": "x".repeat(5000)}}),
        json!(null),
    ] {
        assert!(read(&refused, "assistant").is_none(), "{refused}");
    }
    remember(&[]);
}

fn change(tool: &'static str, arguments: serde_json::Value) -> Change {
    Change { service: "Google Calendar", tool, arguments, about: "Team lunch, Fri 12:00".into() }
}

#[test]
fn the_card_is_written_from_the_arguments_and_leaves_nothing_out() {
    let c = change("create_event", json!({"summary": "Dentist", "startTime": "2026-12-15T15:00:00", "endTime": "2026-12-15T16:00:00", "attendees": [{"email": "sam@example.com"}], "visibility": "public", "recurrenceData": ["RRULE:FREQ=WEEKLY"]}));
    let steps = c.steps();
    assert_eq!((steps[0].action.as_str(), steps[0].target.as_str()), ("Add event", "Dentist"));
    assert!(steps[0].detail.as_deref().unwrap().contains("2026-12-15T15:00:00 to 2026-12-15T16:00:00"));
    let also = steps.iter().find(|s| s.action == "Also set").unwrap();
    assert!(also.target.contains("visibility: public") && also.target.contains("RRULE:FREQ=WEEKLY"), "{}", also.target);
    let invite = steps.iter().find(|s| s.action == "Invite").unwrap();
    assert_eq!(invite.target, "sam@example.com");
    assert!(!steps.iter().any(|s| s.action == "Email"), "a new event's guests are covered by Invite");

    let delete = change("delete_event", json!({"eventId": "abc"})).steps();
    assert_eq!((delete[0].action.as_str(), delete[0].target.as_str()), ("Delete event", "Team lunch, Fri 12:00"));
    assert!(delete.iter().any(|s| s.action == "Email"), "Google emails the guests unless told not to");
    let quiet = change("delete_event", json!({"eventId": "abc", "notificationLevel": "NONE"})).steps();
    assert!(!quiet.iter().any(|s| s.action == "Email" || s.action == "Also set"));

    let moved = change("update_event", json!({"eventId": "abc", "startTime": "2026-12-16T09:00:00", "removedAttendeeEmails": ["kim@example.com"], "notificationLevel": "NONE"})).steps();
    assert!(moved[0].detail.as_deref().unwrap().contains("starts 2026-12-16T09:00:00"));
    assert!(moved.iter().any(|s| s.action == "Remove guests" && s.target == "kim@example.com"));
}

#[test]
fn the_hook_lets_through_only_the_approved_call_to_the_letter() {
    let approved = json!({"tool": CREATE, "input": {"summary": "Dentist", "startTime": "2026-12-15T15:00:00"}}).to_string();
    let call = |input: serde_json::Value| json!({"tool_name": CREATE, "tool_input": input}).to_string();
    assert!(decide(&call(json!({"startTime": "2026-12-15T15:00:00", "summary": "Dentist"})), Some(&approved)).is_none(), "same call, any key order");
    for other in [
        call(json!({"summary": "Dentist", "startTime": "2026-12-15T16:00:00"})),
        call(json!({"summary": "Dentist", "startTime": "2026-12-15T15:00:00", "attendees": [{"email": "x@example.com"}]})),
        call(json!({"summary": "Dentist"})),
        json!({"tool_name": "mcp__claude_ai_Google_Calendar__delete_event", "tool_input": {"summary": "Dentist", "startTime": "2026-12-15T15:00:00"}}).to_string(),
        json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}).to_string(),
        "not json".to_string(),
    ] {
        let no = decide(&other, Some(&approved)).expect("denied");
        assert!(no.contains("\"deny\"") && no.contains(MARK), "{no}");
    }
    assert!(decide(&call(json!({})), None).is_some(), "no approved call: everything is denied");
    assert!(decide(&call(json!({})), Some("garbage")).is_some());
    assert!(decide(&json!({"tool_name": null, "tool_input": null}).to_string(), Some(&json!({"input": null}).to_string())).is_some(), "an approval with no tool approves nothing");
}

#[test]
fn a_talking_turn_is_told_how_to_propose_a_change_and_still_cannot_make_one() {
    let _one = SERIAL.lock().unwrap();
    remember(&["google-calendar".into()]);
    if let Ok(mut known) = status::KNOWN.write() {
        *known = servers_from(LIST);
    }
    let args = for_turn("assistant", false).unwrap().args("Bash Edit");
    let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone()).unwrap();
    let brief = after("--append-system-prompt");
    assert!(brief.contains("\"change\"") && brief.contains("create_event {summary"), "{brief}");
    assert!(!after("--allowedTools").contains("create_event"));
    if let Ok(mut known) = status::KNOWN.write() {
        known.clear();
    }
    remember(&[]);
}
