//! One change to a connected service (add a Google Calendar event, move one, delete one, answer
//! an invitation), made only after the person approves it, and then exactly as approved.
//!
//! Pattern: Command. A talking turn never calls a service's writing tools (they are hidden from
//! it). Instead the engine proposes ONE change in its JSON (`"change": {"tool", "arguments",
//! "about"}`); [`read`] accepts it only when it names a writing tool of a connector this turn
//! uses; [`Change::steps`] writes the approval card from the arguments themselves (never from
//! the engine's own description); [`Change::apply`] runs after Approve.
//!
//! The guarantee is not the prompt. `apply` runs Claude Code with that one tool allowed, every
//! other tool and service hidden, and a PreToolUse hook (this program with `--change-guard`)
//! that compares each call with the approved one ([`decide`]): a call with any other tool, or
//! with arguments that differ in any way, is denied before it reaches the service. The approved
//! call reaches the hook through the `KEEPER_APPROVED_CALL` environment variable, which Claude
//! Code passes on to the hooks it runs; with no approved call, everything is denied.

use std::io::Read;
use std::time::Duration;

use serde_json::{json, Value};

use crate::brain::engines::cli;
use crate::stage::panel::PlanStep;

use super::{for_turn, status, tool_prefix, CATALOGUE};

/// Every denial starts with this, so a denied call is told apart from a refusal by the service.
pub const MARK: &str = "Keeper makes only the change the person approved:";

/// The environment variable that carries the approved call to the hook.
const APPROVED: &str = "KEEPER_APPROVED_CALL";

/// A proposed change larger than this is not a calendar change (and not shown on a card).
const MAX_ARGUMENTS: usize = 4000;

/// How long the call may take: one tool call and a sentence.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The built-in tools the call never needs (the same list the talking turns refuse).
const BUILT_IN: &str = "Bash Edit Write MultiEdit NotebookEdit WebFetch WebSearch Task";

/// One approved-or-not change: which service, which of its writing tools, and the exact
/// arguments. `about` is the engine's own words for the event (never shown as the event's name
/// once `confirm` found the event); `seen` is the event as the turn really read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub service: &'static str,
    pub tool: &'static str,
    pub arguments: Value,
    pub about: String,
    pub seen: Option<Seen>,
}

/// The event a change names, as the turn's own reading calls returned it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Seen {
    /// Its title, when the result was readable (None: the id was there, its title was not).
    pub title: Option<String>,
    pub when: Option<String>,
}

/// What a change that names an event is refused with when the turn never read that event.
pub const NOT_READ: &str = "I couldn't find that event in what I read from your calendar, so I haven't suggested changing it. Ask me again and I'll look it up first.";

/// The object in `v` (at any depth) whose `id` or `eventId` is `id`.
fn find_event<'a>(v: &'a Value, id: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => {
            if ["id", "eventId"].iter().any(|k| map.get(*k).and_then(Value::as_str) == Some(id)) {
                return Some(v);
            }
            map.values().find_map(|x| find_event(x, id))
        }
        Value::Array(items) => items.iter().find_map(|x| find_event(x, id)),
        _ => None,
    }
}

/// A result's JSON: the whole text, or its outermost {…} or […] when it has words around it.
fn json_in(text: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str(text) {
        return Some(v);
    }
    [('{', '}'), ('[', ']')].iter().find_map(|(open, close)| {
        let (start, end) = (text.find(*open)?, text.rfind(*close)?);
        (start < end).then(|| serde_json::from_str(&text[start..=end]).ok()).flatten()
    })
}

/// The change an engine proposes in `mode`, or None: no change, a tool that is not a writing
/// tool of a connector switched on for this mode, or arguments that are not a small object.
pub fn read(raw: &Value, mode: &str) -> Option<Change> {
    let named = raw["tool"].as_str()?.trim();
    let arguments = raw["arguments"].clone();
    if !arguments.is_object() || arguments.to_string().len() > MAX_ARGUMENTS {
        return None;
    }
    let turn = for_turn(mode, false)?;
    let (connector, tool) = turn.using.iter().find_map(|c| {
        let prefix = format!("{}__", tool_prefix(&super::service_name(c)));
        // The bare name ("create_event") or this service's full name; never another service's.
        let bare = if named.contains("__") { named.strip_prefix(&prefix)? } else { named };
        c.writes.iter().find(|w| **w == bare).map(|w| (*c, *w))
    })?;
    let about = raw["about"].as_str().map(|s| clip(s, 120)).unwrap_or_default();
    Some(Change { service: connector.service, tool, arguments, about, seen: None })
}

fn clip(s: &str, n: usize) -> String {
    let one_line = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= n {
        return one_line;
    }
    format!("{}…", one_line.chars().take(n).collect::<String>())
}

/// Arguments the card shows in its own words (the rest are listed as they are).
const NAMED: [&str; 13] = ["summary", "startTime", "endTime", "location", "eventId", "responseStatus", "attendees", "addedAttendees", "attendeeEmails", "addedAttendeeEmails", "removedAttendeeEmails", "notificationLevel", "calendarId"];

impl Change {
    /// For a change to an existing event (it names an `eventId`): find that event in what the
    /// turn's reading calls returned, and keep its real title and start for the card. Err when
    /// the id was never read (the keeper invented or misremembered it): no card is shown then.
    /// A new event names no id and needs nothing.
    pub fn confirm(&mut self, read: &[String]) -> Result<(), &'static str> {
        let Some(id) = self.arguments["eventId"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string) else {
            return if self.tool == "create_event" { Ok(()) } else { Err(NOT_READ) };
        };
        let text_has_it = read.iter().any(|r| r.contains(&id));
        if !text_has_it {
            return Err(NOT_READ);
        }
        let event = read.iter().filter(|r| r.contains(&id)).filter_map(|r| json_in(r)).find_map(|v| find_event(&v, &id).cloned());
        let words = |e: &Value, keys: &[&str]| keys.iter().find_map(|k| e.pointer(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(|s| clip(s, 120)));
        self.seen = Some(match event {
            Some(e) => Seen { title: words(&e, &["/summary", "/title"]), when: words(&e, &["/start/dateTime", "/start/date", "/startTime", "/start"]) },
            None => Seen::default(),
        });
        Ok(())
    }

    /// The tool's name as Claude Code knows it (`mcp__claude_ai_Google_Calendar__create_event`).
    pub fn full_tool(&self) -> String {
        format!("{}__{}", tool_prefix(&self.listed_as()), self.tool)
    }

    /// The name the service is used under now (`super::service_name`): the listing that is
    /// connected when claude.ai lists one service under two names.
    fn listed_as(&self) -> String {
        CATALOGUE.iter().find(|c| c.service == self.service).map(super::service_name).unwrap_or_else(|| self.service.to_string())
    }

    fn text(&self, key: &str) -> Option<String> {
        self.arguments[key].as_str().filter(|s| !s.trim().is_empty()).map(|s| clip(s, 120))
    }

    /// The guests this change invites (whose addresses Google will email).
    fn guests(&self) -> Vec<String> {
        let mut out = vec![];
        for key in ["attendees", "addedAttendees"] {
            out.extend(self.arguments[key].as_array().into_iter().flatten().filter_map(|a| a["email"].as_str().map(|e| clip(e, 80))));
        }
        for key in ["attendeeEmails", "addedAttendeeEmails"] {
            out.extend(self.arguments[key].as_array().into_iter().flatten().filter_map(|e| e.as_str().map(|e| clip(e, 80))));
        }
        out
    }

    /// The approval card's steps, written by Keeper from the arguments: what happens, to which
    /// event, when, who Google will email, and every other argument as it is.
    pub fn steps(&self) -> Vec<PlanStep> {
        let action = match self.tool {
            "create_event" => "Add event",
            "update_event" => "Change event",
            "delete_event" => "Delete event",
            "respond_to_event" => "Answer invitation",
            _ => "Change",
        };
        let calendar = self.text("calendarId").map(|c| format!("calendar {c}")).unwrap_or_else(|| "your main calendar".into());
        let mut detail = vec![format!("in {} ({calendar})", self.service)];
        // An existing event is named as the calendar gave it, never as the keeper described it.
        let name = match &self.seen {
            Some(Seen { title: Some(title), when }) => {
                detail.insert(0, format!("now {}", when.clone().unwrap_or_else(|| "at a time I couldn't read".into())));
                match self.tool {
                    "update_event" => self.text("summary").map(|new| format!("{title}, renamed {new}")).unwrap_or_else(|| title.clone()),
                    _ => title.clone(),
                }
            }
            Some(Seen { title: None, .. }) => format!("the event {} (its title couldn't be read; I took it for \"{}\")", self.text("eventId").unwrap_or_default(), self.about),
            None => self.text("summary").unwrap_or_else(|| "an event".into()),
        };
        match (self.text("startTime"), self.text("endTime")) {
            (Some(start), Some(end)) => detail.push(format!("{start} to {end}")),
            (Some(start), None) => detail.push(format!("starts {start}")),
            (None, Some(end)) => detail.push(format!("ends {end}")),
            (None, None) => {}
        }
        if let Some(place) = self.text("location") {
            detail.push(format!("at {place}"));
        }
        if let Some(answer) = self.text("responseStatus") {
            detail.push(format!("your answer: {answer}"));
        }
        let mut steps = vec![PlanStep { action: action.into(), target: name, detail: Some(clip(&detail.join(", "), 200)) }];
        // Everything else the call would send, as it is: nothing on the call is off the card.
        let rest: Vec<String> = self.arguments.as_object().into_iter().flatten().filter(|(k, _)| !NAMED.contains(&k.as_str())).map(|(k, v)| format!("{k}: {}", v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect();
        if !rest.is_empty() {
            steps.push(PlanStep { action: "Also set".into(), target: clip(&rest.join("; "), 300), detail: None });
        }
        let guests = self.guests();
        if !guests.is_empty() {
            steps.push(PlanStep { action: "Invite".into(), target: clip(&guests.join(", "), 300), detail: Some("Google emails them an invitation".into()) });
        }
        if let Some(gone) = self.arguments["removedAttendeeEmails"].as_array().filter(|a| !a.is_empty()) {
            let gone: Vec<String> = gone.iter().filter_map(|e| e.as_str().map(|e| clip(e, 80))).collect();
            steps.push(PlanStep { action: "Remove guests".into(), target: clip(&gone.join(", "), 300), detail: None });
        }
        // Google emails an event's guests about a change unless told not to.
        let quiet = self.text("notificationLevel").is_some_and(|l| l == "NONE");
        if !quiet && self.tool != "create_event" {
            steps.push(PlanStep { action: "Email".into(), target: "the event's guests, if it has any".into(), detail: Some("Google tells them about the change".into()) });
        }
        steps
    }

    /// The call as the hook must see it: Claude Code's tool name and the exact arguments.
    fn approved_call(&self) -> String {
        json!({ "tool": self.full_tool(), "input": self.arguments }).to_string()
    }

    /// The flags for the one call: no built-in tool, only this writing tool allowed, every other
    /// tool of every known service hidden, and the change guard on every call.
    pub(super) fn args(&self, hook: &str, model: &str) -> Vec<String> {
        let full = self.full_tool();
        let mut hidden: Vec<String> = vec![BUILT_IN.to_string()];
        for c in CATALOGUE {
            let prefix = tool_prefix(&super::service_name(c));
            hidden.extend(c.reads.iter().chain(c.writes).chain(c.refuses).map(|t| format!("{prefix}__{t}")).filter(|t| *t != full));
        }
        let listed_as = self.listed_as();
        hidden.extend(status::known_servers().into_iter().filter(|s| !(s.from_claude_ai && s.name == listed_as)).map(|s| s.prefix()));
        let settings = json!({ "hooks": { "PreToolUse": [ { "matcher": "*", "hooks": [ { "type": "command", "command": hook, "timeout": 10 } ] } ] } }).to_string();
        let mut a: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--tools", "", "--disable-slash-commands", "--setting-sources", ""].map(String::from).to_vec();
        a.extend(["--settings".into(), settings, "--allowedTools".into(), full, "--disallowedTools".into(), hidden.join(" "), "--max-turns".into(), "3".into()]);
        if !model.is_empty() {
            a.extend(["--model".to_string(), model.to_string()]);
        }
        a
    }

    /// Make the approved change: Ok with what the service answered, or Err with why not
    /// (nothing changed then, unless the service itself says otherwise).
    pub async fn apply(&self, model: &str) -> Result<String, String> {
        let program = cli::program("claude").ok_or("Claude Code isn't installed on this computer.")?;
        let hook = crate::brain::look_hook::command_with("--change-guard").ok_or("Keeper couldn't set up its safety check for this change, so it made no change.")?;
        let prompt = format!("Call the tool {} exactly once, with exactly these arguments, nothing added, changed or left out. Then stop.\n{}", self.full_tool(), self.arguments);
        let env = [(APPROVED, self.approved_call())];
        let child = cli::spawn_with(&program, &self.args(&hook, model), &cli::workdir(false), true, &env).map_err(|e| e.to_string())?;
        let full = self.full_tool();
        let mut calls = std::collections::HashSet::new();
        let mut answer: Option<Result<String, String>> = None;
        let run = cli::drive(child, Some(prompt), TIMEOUT, |line| {
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                if let Some(result) = outcome(&v, &full, &mut calls) {
                    answer = Some(result);
                }
            }
            true
        })
        .await;
        match (answer, run) {
            (Some(result), _) => result,
            (None, Err(e)) => Err(format!("The change didn't go through: {e}.")),
            (None, Ok(_)) => Err("The change wasn't made: the call never reached the service.".into()),
        }
    }
}

/// From one stream line: the result of the approved tool's call, when this line carries it.
/// `calls` collects the ids of calls to that tool from the assistant lines before it.
fn outcome(line: &Value, full: &str, calls: &mut std::collections::HashSet<String>) -> Option<Result<String, String>> {
    let items = line["message"]["content"].as_array()?;
    for item in items {
        if item["type"] == "tool_use" && item["name"] == full {
            calls.insert(item["id"].as_str().unwrap_or("").to_string());
        }
        if item["type"] == "tool_result" && calls.contains(item["tool_use_id"].as_str().unwrap_or("")) {
            let text = match &item["content"] {
                Value::String(s) => s.clone(),
                Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(" "),
                other => other.to_string(),
            };
            let text = clip(&text, 400);
            return Some(if item["is_error"].as_bool().unwrap_or(false) { Err(text) } else { Ok(text) });
        }
    }
    None
}

/// The hook's answer for one PreToolUse request: None to let the call through (it is the
/// approved one, to the letter), or the deny JSON. No approved call, or unreadable input: denied.
pub fn decide(input: &str, approved: Option<&str>) -> Option<String> {
    let deny = |why: &str| Some(json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": format!("{MARK} {why}") } }).to_string());
    let Some(want) = approved.and_then(|a| serde_json::from_str::<Value>(a).ok()) else { return deny("there is no approved change.") };
    let Ok(got) = serde_json::from_str::<Value>(input) else { return deny("I couldn't read that request.") };
    if want["tool"].is_string() && got["tool_name"] == want["tool"] && got["tool_input"] == want["input"] {
        return None;
    }
    deny("this is not the change the person approved, so it was not made.")
}

/// Entry for `keeper --change-guard`: read the request on stdin, answer on stdout, exit 0.
pub fn run_hook() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if let Some(answer) = decide(&input, std::env::var(APPROVED).ok().as_deref()) {
        println!("{answer}");
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_one_call_allows_only_its_tool_and_is_guarded() {
        let c = Change { service: "Google Calendar", tool: "delete_event", arguments: json!({"eventId": "e1"}), about: String::new(), seen: None };
        let args = c.args("'/Applications/Keeper.app/Contents/MacOS/keeper' --change-guard", "");
        let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone()).unwrap();
        assert_eq!(after("--allowedTools"), "mcp__claude_ai_Google_Calendar__delete_event");
        let hidden = after("--disallowedTools");
        assert!(hidden.contains("Bash") && hidden.contains("__create_event") && hidden.contains("__list_events"));
        assert!(hidden.contains("__send_message") && hidden.contains("__search_threads"), "every catalogue service's tools, refused ones too");
        assert!(!hidden.split(' ').any(|t| t == "mcp__claude_ai_Google_Calendar__delete_event"));
        assert!(after("--settings").contains("--change-guard"));
        assert_eq!(after("--tools"), "");
        assert!(!args.iter().any(|a| a == "bypassPermissions"));
        assert_eq!(serde_json::from_str::<Value>(&c.approved_call()).unwrap(), json!({"tool": "mcp__claude_ai_Google_Calendar__delete_event", "input": {"eventId": "e1"}}));
    }

    #[test]
    fn the_result_of_the_approved_call_is_read_from_the_stream() {
        let full = "mcp__claude_ai_Google_Calendar__create_event";
        let mut calls = std::collections::HashSet::new();
        let asked = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": full, "input": {}}]}});
        assert!(outcome(&asked, full, &mut calls).is_none());
        let done = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": [{"type": "text", "text": "Created  event\nDentist"}]}]}});
        assert_eq!(outcome(&done, full, &mut calls), Some(Ok("Created event Dentist".into())));
        let denied = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "is_error": true, "content": format!("{MARK} not it")}]}});
        assert!(matches!(outcome(&denied, full, &mut calls), Some(Err(why)) if why.contains(MARK)));
        let other = json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t9", "content": "x"}]}});
        assert!(outcome(&other, full, &mut calls).is_none(), "a result of some other call");
    }
}
