//! What the person's Claude Code has: whether it is signed in with a Claude account (connectors
//! need that login; an API key cannot fetch them), and which services are connected
//! (`claude mcp list`). Only names and states are kept: never an address, a command line or an
//! account detail (`claude auth status` also prints the email, which is read past and dropped).

use std::sync::RwLock;
use std::time::Duration;

use serde::Serialize;

use crate::brain::engines::cli;

/// How long either command may take (`mcp list` connects to every server to check it).
const CHECK_TIMEOUT: Duration = Duration::from_secs(45);

/// One server Claude Code lists: a claude.ai connector or one of the person's own.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    /// "Google Calendar" (a claude.ai connector, without the "claude.ai " in front) or the
    /// person's own server's name.
    pub name: String,
    pub from_claude_ai: bool,
    /// "connected", "needs-sign-in" or "failed".
    pub state: &'static str,
}

impl Server {
    /// The tool-name prefix of this server's tools (for hiding them from a turn).
    pub fn prefix(&self) -> String {
        if self.from_claude_ai {
            super::tool_prefix(&self.name)
        } else {
            super::own_server_prefix(&self.name)
        }
    }
}

/// The servers seen at the last check, for hiding the ones a turn does not use.
pub(super) static KNOWN: RwLock<Vec<Server>> = RwLock::new(Vec::new());

pub fn known_servers() -> Vec<Server> {
    KNOWN.read().map(|k| k.clone()).unwrap_or_default()
}

/// How Claude Code is signed in, as far as connectors care.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Login {
    /// Not installed on this Mac.
    NotInstalled,
    /// Installed, not signed in.
    SignedOut,
    /// Signed in with an API key or another provider: connectors need a Claude account login.
    NotClaudeAccount,
    /// Signed in with a Claude account: connectors can be used.
    ClaudeAccount,
}

/// Check the login and the connected services now (both commands at once).
pub async fn check() -> (Login, Vec<Server>) {
    let Some(program) = cli::program("claude") else { return (Login::NotInstalled, Vec::new()) };
    let dir = cli::workdir(false);
    let auth_args: Vec<String> = ["auth", "status"].map(String::from).to_vec();
    let list_args: Vec<String> = ["mcp", "list"].map(String::from).to_vec();
    let (auth, list) = tokio::join!(cli::run(&program, &auth_args, &dir, CHECK_TIMEOUT, |_| true), cli::run(&program, &list_args, &dir, CHECK_TIMEOUT, |_| true));
    let login = auth.map(|r| login_from(&r.stdout)).unwrap_or(Login::SignedOut);
    let servers = list.map(|r| servers_from(&r.stdout)).unwrap_or_default();
    if let Ok(mut known) = KNOWN.write() {
        *known = servers.clone();
    }
    (login, servers)
}

/// `claude auth status` (JSON) → the login. Only `loggedIn` and `authMethod` are read.
pub fn login_from(json: &str) -> Login {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json.trim()) else { return Login::SignedOut };
    match (v["loggedIn"].as_bool(), v["authMethod"].as_str()) {
        (Some(true), Some("claude.ai")) => Login::ClaudeAccount,
        (Some(true), _) => Login::NotClaudeAccount,
        _ => Login::SignedOut,
    }
}

/// `claude mcp list` → the servers, one per line "name: address-or-command - ✔ Connected".
/// The address or command is never kept.
pub fn servers_from(text: &str) -> Vec<Server> {
    text.lines().filter_map(server_from).collect()
}

fn server_from(line: &str) -> Option<Server> {
    let (name, rest) = line.trim().split_once(": ")?;
    let (_, status) = rest.rsplit_once(" - ")?;
    let state = if status.contains("Connected") {
        "connected"
    } else if status.contains("authentication") || status.contains("auth") {
        "needs-sign-in"
    } else {
        "failed"
    };
    let (name, from_claude_ai) = match name.strip_prefix("claude.ai ") {
        Some(service) => (service, true),
        None => (name, false),
    };
    (!name.is_empty()).then(|| Server { name: name.to_string(), from_claude_ai, state })
}
