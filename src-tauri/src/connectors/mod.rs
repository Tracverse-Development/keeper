//! Connectors: services the person has connected to their OWN Claude account (Google Calendar,
//! Gmail, Canva… at claude.ai), used by a keeper whose brain is Claude Code. Keeper never sees
//! the person's sign-in to those services or to Claude: Claude Code fetches the connectors with
//! its own login, and Keeper only decides, per turn, which of their tools that turn may call.
//!
//! Pattern: a Facade over Claude Code's connector support. The catalogue below is the ONE list of
//! services Keeper knows how to use; each names the modes that may use it, the tools it may call
//! (reading only; a change goes through the person's approval, `change`) and what it says to the
//! engine. A connector is used only when:
//! - the person switched it on in Settings (`Settings::connectors`, off by default),
//! - the turn's mode is one the connector names,
//! - the brain is Claude Code and the turn is a talking turn: an acting turn runs Claude Code
//!   with every permission (`bypassPermissions`), where an allow-list would mean nothing, so
//!   acting turns keep connectors off (`--strict-mcp-config`).
//!
//! The guarantee is Claude Code's own permission check, not the prompt: the turn runs in the
//! default permission mode, where a tool missing from `--allowedTools` is refused (a headless
//! run has nobody to ask), and every other connected service is hidden with `--disallowedTools`.
//!
//! Using one: `claude::args` asks [`for_turn`] and, when it answers, adds [`TurnConnectors::args`]
//! in place of its usual no-tools flags; `assistant::source` asks [`steps_aside`] before an
//! instant answer the connector does better ("what's on my calendar" from Google, not the Mac).

mod catalogue;
pub mod change;
pub mod commands;
mod gmail;
mod status;

use std::sync::RwLock;

pub use catalogue::{Connector, CATALOGUE};

/// The connectors the person switched on (catalogue ids), kept here so building a turn's command
/// line needs no file read. Set from the settings at launch and on every change (`remember`).
static SWITCHED_ON: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// Remember which connectors are switched on (called with the settings at launch and on change).
pub fn remember(ids: &[String]) {
    if let Ok(mut on) = SWITCHED_ON.write() {
        *on = ids.to_vec();
    }
}

fn switched_on(id: &str) -> bool {
    SWITCHED_ON.read().map(|on| on.iter().any(|x| x == id)).unwrap_or(false)
}

/// Check the Claude account's services now (at launch, when a connector is on).
pub async fn check_now() {
    status::check().await;
}

/// The connectors one turn may use: what is switched on and offered in `mode`.
pub struct TurnConnectors {
    using: Vec<&'static Connector>,
}

/// The connectors a turn in `mode` may use, or None (connectors stay off): nothing switched on
/// for this mode, or an acting turn (`may_act`, see the module doc).
pub fn for_turn(mode: &str, may_act: bool) -> Option<TurnConnectors> {
    if may_act {
        return None;
    }
    let using: Vec<_> = CATALOGUE.iter().filter(|c| c.modes.contains(&mode) && switched_on(c.id)).collect();
    (!using.is_empty()).then_some(TurnConnectors { using })
}

/// Whether the instant ability `ability` should leave this ask to the mind, because a connector
/// switched on for `mode` answers it from the person's own service (only with Claude Code as the
/// brain: no other engine can reach connectors).
pub fn steps_aside(mode: &str, brain: &str, ability: &str) -> bool {
    brain == "claude" && for_turn(mode, false).is_some_and(|t| t.using.iter().any(|c| c.replaces.contains(&ability)))
}

/// The tool-name prefix Claude Code gives a claude.ai connector's tools: "Google Calendar" →
/// `mcp__claude_ai_Google_Calendar` (anything but letters and digits becomes `_`).
pub fn tool_prefix(service: &str) -> String {
    format!("mcp__claude_ai_{}", plain_name(service))
}

/// The name a catalogue service is used under: of its names (`service`, then `aliases`), the
/// first that the Claude account lists as connected, else the first it lists at all, else
/// `service`. Turns, hiding and Settings all go through this, so two listings of one service
/// (claude.ai's "Gmail" and "GMAIL_MCP") make one row and one set of allowed tools.
pub fn service_name(c: &Connector) -> String {
    name_among(c, &status::known_servers())
}

/// [`service_name`] against a given list of servers (Settings has its own fresh list).
pub(crate) fn name_among(c: &Connector, servers: &[status::Server]) -> String {
    let listed = |name: &str, connected: bool| servers.iter().any(|s| s.from_claude_ai && s.name == name && (!connected || s.state == "connected"));
    let names = || std::iter::once(c.service).chain(c.aliases.iter().copied());
    names().find(|n| listed(n, true)).or_else(|| names().find(|n| listed(n, false))).unwrap_or(c.service).to_string()
}

/// The prefix of one of the person's OWN Claude Code servers (not a claude.ai connector).
fn own_server_prefix(name: &str) -> String {
    format!("mcp__{}", plain_name(name))
}

fn plain_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

/// How a talking turn proposes a change it may not make itself (`change`).
const PROPOSE: &str = "You cannot change it yourself: its tools that change things are not yours. When the person asks you to \
add, move, change or delete something there, or to answer an invitation, first read what you need (an event's id), then put \
ONE proposed change in your JSON as \"change\": {\"tool\": \"<one of the tools below>\", \"arguments\": {<its exact arguments>}, \
\"about\": \"<the event's title and time, as you read them>\"}, and a one-sentence reply asking them to approve it. Keeper shows \
them exactly that change and makes it only if they approve, so never say it is done. The tools and their arguments:";

/// What the engine is told about one connector: what it is for, and how to propose a change.
fn brief(c: &Connector) -> String {
    if c.writes.is_empty() {
        return c.brief.to_string();
    }
    format!("{}\n{PROPOSE} {}", c.brief, c.changes)
}

/// The most model turns a connector turn may take: a look-up or two, then the answer.
const MAX_TURNS: &str = "6";

impl TurnConnectors {
    /// The flags for a talking turn that uses these connectors, in place of `--tools ""` alone:
    /// no built-in tools, only these connectors' reading tools allowed, every other known server
    /// hidden, and what each connector says appended to the system prompt. `refused`: tools that
    /// stay refused whatever is connected (the acting tools).
    pub fn args(&self, refused: &str) -> Vec<String> {
        let allowed: Vec<String> = self.using.iter().flat_map(|c| c.reads.iter().map(move |t| format!("{}__{t}", tool_prefix(&service_name(c))))).collect();
        let mut hidden = vec![refused.to_string()];
        hidden.extend(self.writes());
        hidden.extend(status::known_servers().into_iter().filter(|s| !self.uses(s)).map(|s| s.prefix()));
        let brief: Vec<String> = self.using.iter().map(|c| brief(c)).collect();
        vec![
            "--append-system-prompt".into(),
            brief.join("\n\n"),
            "--tools".into(),
            String::new(),
            "--disable-slash-commands".into(),
            "--setting-sources".into(),
            String::new(),
            "--allowedTools".into(),
            allowed.join(" "),
            "--disallowedTools".into(),
            hidden.join(" "),
            "--max-turns".into(),
            MAX_TURNS.into(),
        ]
    }

    /// The tools of the services in use that change things, and those Keeper refuses: named as
    /// refused, so they are not even offered (an allow-list alone would still show them).
    fn writes(&self) -> Vec<String> {
        self.using.iter().flat_map(|c| c.writes.iter().chain(c.refuses.iter()).map(move |t| format!("{}__{t}", tool_prefix(&service_name(c))))).collect()
    }

    fn uses(&self, server: &status::Server) -> bool {
        server.from_claude_ai && self.using.iter().any(|c| service_name(c) == server.name)
    }
}

#[cfg(test)]
mod tests;
