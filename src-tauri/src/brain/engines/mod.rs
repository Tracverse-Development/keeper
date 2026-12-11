//! Every engine the assistant can think with, in one catalogue, and how to tell which ones
//! work on this computer right now. Agent CLIs are driven the way Foreman drives them, using
//! the person's own subscriptions (Claude, ChatGPT/Codex, Google); nothing here holds a key.

pub mod claude;
mod claude_failure;
pub mod cli;
pub mod codex;
pub mod control;
pub mod fence;
pub mod gemini;
pub mod hermes;
pub mod ollama;
pub mod setup;
pub mod warm;

use serde::Serialize;

/// Where an engine thinks, for the person's privacy choice.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// On this computer.
    Device,
    /// The engine's own service (the person's subscription).
    Cloud,
}

pub struct EngineSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub blurb: &'static str,
    pub place: Place,
    /// Can it act on the computer (run commands, edit files) when allowed? Only an engine whose
    /// every command Keeper checks BEFORE it runs (Claude Code: the look, plan and keep hooks,
    /// FIX-0077/0078) may act. Codex, Gemini and Hermes stay talking-only until theirs is proven
    /// (DESK-ACT-001): an after-the-fact stop or an instruction is not a gate.
    pub can_act: bool,
}

pub const CATALOGUE: &[EngineSpec] = &[
    EngineSpec { id: "claude", label: "Claude Code", blurb: "Your Claude subscription, through the Claude Code app on this Mac.", place: Place::Cloud, can_act: true },
    EngineSpec { id: "codex", label: "Codex", blurb: "Your ChatGPT subscription, through OpenAI's Codex app.", place: Place::Cloud, can_act: false },
    EngineSpec { id: "gemini", label: "Gemini CLI", blurb: "Your Google account, through the Gemini CLI.", place: Place::Cloud, can_act: false },
    EngineSpec { id: "hermes", label: "Hermes + Blackbox", blurb: "The Hermes agent, with Agent Blackbox guarding every action.", place: Place::Cloud, can_act: false },
    EngineSpec { id: "ollama", label: "Local model", blurb: "A model running on this Mac through Ollama.", place: Place::Device, can_act: false },
    EngineSpec { id: "reflex", label: "Built-in mind", blurb: "No model: memory, reminders, apps. Always available.", place: Place::Device, can_act: false },
];

pub fn spec(id: &str) -> Option<&'static EngineSpec> {
    CATALOGUE.iter().find(|e| e.id == id)
}

/// Whether the engine `id` may act on the computer at all (`EngineSpec::can_act`; unknown: no).
pub fn may_act(id: &str) -> bool {
    spec(id).is_some_and(|s| s.can_act)
}

pub fn label(id: &str) -> &'static str {
    spec(id).map(|e| e.label).unwrap_or("Built-in mind")
}

/// An engine as the window shows it: what it is and whether it works here right now.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub id: &'static str,
    pub label: &'static str,
    pub blurb: &'static str,
    pub place: Place,
    pub can_act: bool,
    pub available: bool,
    /// Why it is not available, as a next step for the person.
    pub problem: Option<String>,
    /// The models it offers (empty = only the engine's own default; a custom name is also allowed).
    pub models: Vec<ModelOption>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelOption {
    pub id: String,
    pub name: String,
}

fn option(id: &str, name: &str) -> ModelOption {
    ModelOption { id: id.into(), name: name.into() }
}

/// Claude Code accepts its aliases and full model ids (`--model`); Foreman's list, newest first.
fn claude_models() -> Vec<ModelOption> {
    vec![
        option("opus", "Opus (latest)"),
        option("sonnet", "Sonnet (latest)"),
        option("haiku", "Haiku (latest, fastest)"),
        option("claude-opus-5-5", "Opus 5.5"),
        option("claude-fable-5-2", "Fable 5.2"),
        option("claude-sonnet-5-5", "Sonnet 5.5"),
        option("claude-haiku-5-5", "Haiku 5.5"),
    ]
}

/// The models this Codex install offers, from the list the Codex CLI keeps itself
/// (`~/.codex/models_cache.json`, entries marked for its picker), as Foreman reads it.
fn codex_models() -> Vec<ModelOption> {
    let home = std::env::var("CODEX_HOME").map(std::path::PathBuf::from).ok().or_else(|| dirs::home_dir().map(|h| h.join(".codex")));
    let Some(cache) = home.and_then(|h| std::fs::read(h.join("models_cache.json")).ok()).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else {
        return vec![];
    };
    cache["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| Some(option(m["slug"].as_str()?, m["display_name"].as_str().or(m["slug"].as_str())?)))
        .collect()
}

/// Is the engine usable here? Cheap checks only (program present, signed in where the CLI says).
pub async fn detect_all() -> Vec<EngineStatus> {
    let mut out = Vec::new();
    for e in CATALOGUE {
        let (problem, models) = match e.id {
            "claude" => (missing("claude", "Install Claude Code (claude.com/claude-code) and sign in."), claude_models()),
            "codex" => (codex_problem().await, codex_models()),
            "gemini" => (missing("gemini", "Install the Gemini CLI and sign in."), vec![]),
            "hermes" => (missing("hermes", "Install Hermes (Agent Blackbox) first."), vec![]),
            "ollama" => {
                let models = ollama::models().await;
                (models.is_empty().then(|| "Install Ollama (ollama.com) and pull a model, such as llama3.2.".to_string()), models.iter().map(|m| option(m, m)).collect())
            }
            _ => (None, vec![]),
        };
        out.push(EngineStatus { id: e.id, label: e.label, blurb: e.blurb, place: e.place, can_act: e.can_act, available: problem.is_none(), problem, models });
    }
    out
}

fn missing(program: &str, help: &str) -> Option<String> {
    cli::program(program).is_none().then(|| help.to_string())
}

async fn codex_problem() -> Option<String> {
    let status = match cli::program("codex") {
        Some(program) => tokio::process::Command::new(program).args(["login", "status"]).output().await.ok().map(|out| String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)),
        None => None,
    };
    codex_verdict(cli::program("codex").is_some(), status.as_deref())
}

/// Codex's problem from what this Mac has: not installed, installed but signed out, or none.
/// FIX-0068: a Mac without Codex listed it as ready (the missing program ended the check early).
fn codex_verdict(installed: bool, login_status: Option<&str>) -> Option<String> {
    if !installed {
        return Some("Install Codex (openai.com/codex) and sign in with your ChatGPT account.".into());
    }
    login_status.is_some_and(|text| text.contains("Not logged in")).then(|| "Codex is installed but not signed in: run `codex login`.".to_string())
}

/// What an engine answers when the plan guard stopped it: what happened, in the keeper's words,
/// with the steps it took before stopping (they are still recorded on the DKG).
pub fn stopped_by_plan(verdict: &str, steps: Vec<crate::brain::context::AgentStep>) -> crate::brain::Thought {
    let done = steps.len().saturating_sub(1);
    let before = match done {
        0 => String::new(),
        1 => " I'd finished one step before that.".to_string(),
        n => format!(" I'd finished {n} steps before that."),
    };
    let next = if verdict.starts_with("I was only going to look") { " Ask me to make the change, and I'll show you a plan first." } else { " Tell me if you want it included, and I'll show you a new plan." };
    crate::brain::Thought {
        reply: format!("I stopped. {verdict}{before}{next}"),
        steps,
        ..crate::brain::Thought::default()
    }
}

#[cfg(test)]
mod tests {
    // DESK-ACT-001: only an engine with a proven before-each-command check acts on the computer.
    #[test]
    fn only_claude_code_acts_until_another_engine_is_checked_before_each_command() {
        let acting: Vec<&str> = super::CATALOGUE.iter().filter(|e| e.can_act).map(|e| e.id).collect();
        assert_eq!(acting, ["claude"], "an engine joins only with its PreToolUse-style check proven live");
        assert!(!super::may_act("codex") && !super::may_act("gemini") && !super::may_act("hermes") && !super::may_act("unknown"));
    }

    #[test]
    fn codex_is_ready_only_when_installed_and_signed_in() {
        assert!(super::codex_verdict(false, None).unwrap().starts_with("Install Codex"), "FIX-0068");
        assert!(super::codex_verdict(true, Some("Not logged in")).unwrap().contains("not signed in"));
        assert_eq!(super::codex_verdict(true, Some("Logged in using ChatGPT")), None);
    }
}