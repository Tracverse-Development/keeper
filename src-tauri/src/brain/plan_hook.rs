//! The plan hook (DESK-APPROVAL-001): while an acting engine carries out a plan the person
//! approved, Claude Code asks Keeper before every tool call (a PreToolUse hook that runs this
//! same program with `--plan-guard <plan>`), and a call outside the plan is DENIED before it
//! runs. Before this, the only hold was the streaming guard, which stops the engine when it SEES
//! the call: the call could already be running by then. The streaming guard stays: it still ends
//! the run at the first call outside the plan, now one that never ran.
//!
//! The approved steps travel in the hook's own command line (base64url JSON), never in a file or
//! the environment, so the hook judges exactly the plan of this run, and a warm spare started for
//! another turn (`warm`) can never carry it.

use std::io::Read;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::Value;

use super::context::AgentStep;
use super::guard::PlanGuard;
use crate::stage::panel::PlanStep;

/// Every denial starts with this, so the run's record tells a denied call from one that ran.
pub const MARK: &str = "Keeper keeps to the plan you approved:";

/// The longest plan carried in a command line (a plan is a handful of short steps).
const MAX_PLAN: usize = 16 * 1024;

/// The `--settings` value that installs the plan hook for every tool, carrying `steps`
/// (None when the plan is too long or this program's path can't be put in a command).
pub fn settings(steps: &[PlanStep]) -> Option<String> {
    let plan = URL_SAFE_NO_PAD.encode(serde_json::to_vec(steps).ok()?);
    if plan.len() > MAX_PLAN {
        return None;
    }
    let command = format!("{} {plan}", super::look_hook::command_with("--plan-guard")?);
    Some(serde_json::json!({ "hooks": { "PreToolUse": [ { "matcher": "*", "hooks": [ { "type": "command", "command": command, "timeout": 10 } ] } ] } }).to_string())
}

/// The steps a `--plan-guard` argument carries (None when it isn't one Keeper wrote).
fn steps_of(plan: &str) -> Option<Vec<PlanStep>> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(plan).ok()?).ok()
}

/// The hook's answer for one PreToolUse input under the plan `plan`: None to allow, or the deny
/// JSON. An unreadable plan or request is denied (fails closed), reads included only for the
/// request: with no plan to judge by, only reading is allowed.
pub fn decide(input: &str, plan: &str, home: &std::path::Path) -> Option<String> {
    let deny = |why: &str| Some(serde_json::json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": format!("{MARK} {why} Do only the approved steps, then stop and say what is left.") } }).to_string());
    let Ok(v) = serde_json::from_str::<Value>(input) else { return deny("I couldn't read that request.") };
    let guard = match steps_of(plan) {
        Some(steps) => PlanGuard::new(&steps, home),
        None => PlanGuard::read_only(home),
    };
    let tool = v["tool_name"].as_str().unwrap_or("").to_string();
    let detail = ["command", "file_path", "path", "url", "pattern", "query"].iter().find_map(|k| v["tool_input"][*k].as_str()).unwrap_or("").to_string();
    guard.judge(&AgentStep { tool, detail }).and_then(|why| deny(&why))
}

/// Entry for `keeper --plan-guard <plan>`: read the request on stdin, answer on stdout, exit 0.
pub fn run_hook() {
    let plan = std::env::args().nth(2).unwrap_or_default();
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if let Some(answer) = decide(&input, &plan, &dirs::home_dir().unwrap_or_default()) {
        println!("{answer}");
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn plan() -> String {
        let steps = vec![
            PlanStep { action: "create".into(), target: "/Users/a/Documents/PDFs".into(), detail: None },
            PlanStep { action: "move".into(), target: "each PDF in ~/Downloads".into(), detail: Some("into Documents/PDFs".into()) },
        ];
        let settings: Value = serde_json::from_str(&settings(&steps).expect("settings")).unwrap();
        let command = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"].as_str().unwrap().to_string();
        assert!(command.contains("--plan-guard "), "{command}");
        command.rsplit(' ').next().unwrap().to_string()
    }

    fn ask(tool: &str, key: &str, value: &str) -> String {
        serde_json::json!({ "tool_name": tool, "tool_input": { key: value } }).to_string()
    }

    // DESK-APPROVAL-001: a call outside the approved plan is refused before it runs.
    #[test]
    fn the_plan_runs_and_a_step_outside_it_is_denied_before_it_runs() {
        let (home, plan) = (Path::new("/Users/a"), plan());
        assert_eq!(decide(&ask("Bash", "command", "mkdir -p /Users/a/Documents/PDFs"), &plan, home), None);
        assert_eq!(decide(&ask("Bash", "command", "mv /Users/a/Downloads/tax.pdf /Users/a/Documents/PDFs/"), &plan, home), None);
        assert_eq!(decide(&ask("Read", "file_path", "/etc/hosts"), &plan, home), None, "looking is allowed");
        let outside = decide(&ask("Bash", "command", "mv /Users/a/Pictures/me.jpg /tmp/"), &plan, home).expect("denied");
        assert!(outside.contains("\"deny\"") && outside.contains(MARK) && outside.contains("me.jpg"), "{outside}");
        let delete = decide(&ask("Bash", "command", "rm /Users/a/Downloads/tax.pdf"), &plan, home).expect("denied");
        assert!(delete.contains("Deleting something"), "the plan never deletes: {delete}");
        assert!(decide(&ask("Write", "file_path", "/Users/a/.zshrc"), &plan, home).is_some());
    }

    #[test]
    fn with_no_plan_it_can_read_only_reads_pass() {
        let home = Path::new("/Users/a");
        assert!(decide("not json", &plan(), home).is_some(), "an unreadable request is denied");
        assert_eq!(decide(&ask("Bash", "command", "ls ~/Downloads"), "garbled!", home), None);
        assert!(decide(&ask("Bash", "command", "mkdir -p /Users/a/Documents/PDFs"), "garbled!", home).is_some(), "no plan, no change");
        assert!(decide(&ask("Bash", "command", "mkdir -p /Users/a/Documents/PDFs"), "", home).is_some());
    }
}
