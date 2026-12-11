//! Google's Gemini CLI (`gemini -p`), plain text answers. Its JSON event stream is not read yet,
//! so its tool calls are not recorded step by step (KNOWN_ISSUES DESK-GEMINI-001); `--yolo` lets
//! it act when the person allows that.
//!
//! A talking turn is read-only (`--approval-mode plan`) and runs inside macOS's sandbox, fenced
//! off Keeper's own places (`fence`, DESK-READ-ENGINES-001). Where that sandbox does not exist,
//! a talking turn is refused rather than run unfenced.

use std::path::{Path, PathBuf};

use super::cli::{self, ACT_TIMEOUT, CHAT_TIMEOUT};
use super::fence::Fence;
use crate::brain::context::{Context, Thought};
use crate::brain::prompt;
use crate::kernel::{DeskError, Result};

/// Said when a talking turn cannot be fenced on this computer.
const NO_FENCE: &str = "Gemini can only talk here inside macOS's sandbox, which keeps it out of Keeper's own files. Choose another brain on this computer.";

/// What to start for one turn: the program, its arguments and extra environment.
#[derive(Debug, PartialEq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(&'static str, String)>,
}

/// The launch for `ctx`: a talking turn wraps `gemini` in the OS sandbox `runner` with the fence's
/// profile (none on this computer: refused), switches Gemini's own sandbox off (one cannot start
/// inside another) and asks for its read-only `plan` mode.
pub fn launch(ctx: &Context, model: &str, gemini: &Path, fence: &Fence, runner: Option<&Path>) -> Result<Launch> {
    let mut args = vec!["-p".to_string(), prompt::system(ctx)];
    if !model.is_empty() {
        args.extend(["-m".to_string(), model.to_string()]);
    }
    if ctx.may_act {
        args.push("--yolo".into());
        return Ok(Launch { program: gemini.to_path_buf(), args, env: vec![] });
    }
    let Some(runner) = runner else {
        return Err(DeskError::Brain(NO_FENCE.into()));
    };
    args.extend(["--approval-mode".to_string(), "plan".to_string()]);
    let mut wrapped = vec!["-p".to_string(), fence.seatbelt_profile(), gemini.display().to_string()];
    wrapped.extend(args);
    Ok(Launch { program: runner.to_path_buf(), args: wrapped, env: vec![("GEMINI_SANDBOX", "false".into())] })
}

pub async fn think(ctx: &Context, model: &str) -> Result<Thought> {
    let program = cli::program("gemini").ok_or_else(|| DeskError::Brain("The Gemini CLI is not installed".into()))?;
    let cwd = cli::workdir(ctx.may_act);
    let runner = crate::platform::sandbox_runner();
    let run = launch(ctx, model, &program, &Fence::here(&cwd), runner.as_deref())?;
    let timeout = if ctx.may_act { ACT_TIMEOUT } else { CHAT_TIMEOUT };
    let env: Vec<(&str, String)> = run.env.iter().map(|(k, v)| (*k, v.clone())).collect();
    let child = cli::spawn_with(&run.program, &run.args, &cwd, false, &env)?;
    let done = cli::drive(child, None, timeout, |_| true).await?;
    if !done.success || done.stdout.trim().is_empty() {
        return Err(DeskError::Brain(cli::short(&done.stderr, 200)));
    }
    Ok(prompt::read(&done.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(may_act: bool) -> Context {
        Context { said: "hi".into(), assistant_name: "K".into(), identity: String::new(), facts: vec![], recent: vec![], elsewhere: vec![], now_local: String::new(), may_act, visual: false, guard: None, can_act: may_act, job: String::new(), feelings: None, style: String::new(), attached: None, page: None }
    }

    fn fence() -> Fence {
        Fence::around(&[PathBuf::from("/nowhere/Keeper")], Path::new("/nowhere/Keeper/workspace"))
    }

    // DESK-READ-ENGINES-001: a talking turn is Gemini inside sandbox-exec with the fence, its own
    // sandbox off and its read-only plan mode on.
    #[test]
    fn a_talking_turn_runs_gemini_inside_the_fence() {
        let gemini = Path::new("/opt/bin/gemini");
        let run = launch(&ctx(false), "m1", gemini, &fence(), Some(Path::new("/os/sandbox"))).unwrap();
        assert_eq!(run.program, PathBuf::from("/os/sandbox"));
        assert_eq!(run.args[0], "-p");
        assert_eq!(run.args[1], fence().seatbelt_profile());
        assert_eq!(run.args[2], "/opt/bin/gemini");
        assert_eq!(run.args[3], "-p");
        assert_eq!(run.args[5..], ["-m", "m1", "--approval-mode", "plan"]);
        assert_eq!(run.env, vec![("GEMINI_SANDBOX", "false".to_string())]);
    }

    #[test]
    fn without_the_sandbox_a_talking_turn_is_refused() {
        let err = launch(&ctx(false), "", Path::new("/opt/bin/gemini"), &fence(), None).unwrap_err();
        assert!(err.to_string().contains("macOS's sandbox"));
    }
}
