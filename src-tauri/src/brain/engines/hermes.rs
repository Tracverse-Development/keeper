//! The Hermes agent (guarded by Agent Blackbox), one turn at a time with `hermes -z`.
//! Hermes's model provider may be in the cloud: the window says so before the person picks it.

use super::cli::{self, ACT_TIMEOUT, CHAT_TIMEOUT};
use crate::brain::context::{Context, Thought};
use crate::brain::prompt;
use crate::kernel::{DeskError, Result};

/// A toolset that touches nothing (task planning, held in the run). `hermes -z` loads the person's
/// usual tools (terminal, files, code, computer use) with its approvals bypassed; an explicit
/// `--toolsets` replaces them, so a talking turn gets only this one (Hermes's own `oneshot.py`).
const TALKING_TOOLSET: &str = "todo";

/// `hermes -z <prompt>`, held to the talking toolset unless the turn may act (DESK-ACT-001: Hermes
/// never may until Keeper checks its every command; see `engines::may_act`).
fn args(ctx: &Context, text: String) -> Vec<String> {
    let mut a = vec!["-z".to_string(), text];
    if !ctx.may_act {
        a.extend(["--toolsets".to_string(), TALKING_TOOLSET.to_string()]);
    }
    a
}

pub async fn think(ctx: &Context) -> Result<Thought> {
    let hermes = cli::program("hermes").ok_or_else(|| DeskError::Brain("Hermes is not installed".into()))?;
    let text = prompt::system(ctx);
    let timeout = if ctx.may_act { ACT_TIMEOUT } else { CHAT_TIMEOUT };
    let run = cli::run(&hermes, &args(ctx, text), &cli::workdir(ctx.may_act), timeout, |_| true).await?;
    let all = format!("{}{}", run.stdout, run.stderr);
    if all.contains("not connected to any AI provider") {
        return Err(DeskError::Brain("Hermes is installed but not connected to a model yet (run `hermes model`)".into()));
    }
    if !run.success {
        return Err(DeskError::Brain(cli::short(all.lines().last().unwrap_or("Hermes failed"), 200)));
    }
    Ok(prompt::read(&run.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESK-ACT-001: a Hermes turn that may not act never loads Hermes's terminal, file or
    // computer-use tools (its one-shot mode would run them with approvals bypassed).
    #[test]
    fn a_talking_turn_gets_only_the_talking_toolset() {
        let ctx = Context { said: "hi".into(), assistant_name: "K".into(), identity: String::new(), facts: vec![], recent: vec![], elsewhere: vec![], now_local: String::new(), may_act: false, visual: false, guard: None, can_act: false, job: String::new(), feelings: None, style: String::new(), attached: None, page: None };
        let a = args(&ctx, "prompt".into());
        assert_eq!(a, ["-z", "prompt", "--toolsets", "todo"]);
    }
}
