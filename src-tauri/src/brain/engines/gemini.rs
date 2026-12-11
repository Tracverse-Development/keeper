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
/// The folders Gemini keeps its own state in, the only places outside its workspace a talking
/// turn may write (G16.2; from Gemini CLI 0.73's own sandbox profiles): its home `.gemini`
/// (`GEMINI_CLI_HOME` moves the home it sits in), `~/.cache`, `~/.npm`, this user's temporary
/// folder and the cache folder beside it (`…/T` → `…/C`), and the devices (`/dev`).
pub fn state_folders(home: &Path, gemini_home: Option<&Path>, temp: &Path) -> Vec<PathBuf> {
    let mut all = vec![gemini_home.unwrap_or(home).join(".gemini"), home.join(".cache"), home.join(".npm"), temp.to_path_buf(), PathBuf::from("/dev")];
    if temp.file_name().is_some_and(|n| n == "T") {
        if let Some(parent) = temp.parent() {
            all.push(parent.join("C"));
        }
    }
    all
}

pub fn launch(ctx: &Context, model: &str, gemini: &Path, fence: &Fence, writable: &[PathBuf], runner: Option<&Path>) -> Result<Launch> {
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
    let mut wrapped = vec!["-p".to_string(), fence.seatbelt_profile(writable), gemini.display().to_string()];
    wrapped.extend(args);
    Ok(Launch { program: runner.to_path_buf(), args: wrapped, env: vec![("GEMINI_SANDBOX", "false".into())] })
}

pub async fn think(ctx: &Context, model: &str) -> Result<Thought> {
    let program = cli::program("gemini").ok_or_else(|| DeskError::Brain("The Gemini CLI is not installed".into()))?;
    let cwd = cli::workdir(ctx.may_act);
    let runner = crate::platform::sandbox_runner();
    let home = dirs::home_dir().unwrap_or_default();
    let gemini_home = std::env::var_os("GEMINI_CLI_HOME").map(PathBuf::from);
    let writable = state_folders(&home, gemini_home.as_deref(), &std::env::temp_dir());
    let run = launch(ctx, model, &program, &Fence::here(&cwd), &writable, runner.as_deref())?;
    let timeout = if ctx.may_act { ACT_TIMEOUT } else { CHAT_TIMEOUT };
    let env: Vec<(&str, String)> = run.env.iter().map(|(k, v)| (*k, v.clone())).collect();
    let child = cli::spawn_with(&run.program, &run.args, &cwd, false, &env)?;
    let done = cli::drive(child, None, timeout, |_| true).await?;
    if !done.success || done.stdout.trim().is_empty() {
        return Err(DeskError::Brain(super::failure::from_raw("gemini", &done.stderr)));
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
        let run = launch(&ctx(false), "m1", gemini, &fence(), &[PathBuf::from("/h/.gemini")], Some(Path::new("/os/sandbox"))).unwrap();
        assert_eq!(run.program, PathBuf::from("/os/sandbox"));
        assert_eq!(run.args[0], "-p");
        assert_eq!(run.args[1], fence().seatbelt_profile(&[PathBuf::from("/h/.gemini")]));
        assert_eq!(run.args[2], "/opt/bin/gemini");
        assert_eq!(run.args[3], "-p");
        assert_eq!(run.args[5..], ["-m", "m1", "--approval-mode", "plan"]);
        assert_eq!(run.env, vec![("GEMINI_SANDBOX", "false".to_string())]);
    }

    #[test]
    fn without_the_sandbox_a_talking_turn_is_refused() {
        let err = launch(&ctx(false), "", Path::new("/opt/bin/gemini"), &fence(), &[], None).unwrap_err();
        assert!(err.to_string().contains("macOS's sandbox"));
    }

    // G16.2: Gemini may write only where it keeps its own state.
    #[test]
    fn gemini_writes_only_its_own_state_folders() {
        let home = Path::new("/Users/p");
        let temp = Path::new("/private/var/folders/xy/abc/T");
        let all = state_folders(home, None, temp);
        let want: Vec<PathBuf> = ["/Users/p/.gemini", "/Users/p/.cache", "/Users/p/.npm", "/private/var/folders/xy/abc/T", "/dev", "/private/var/folders/xy/abc/C"].iter().map(PathBuf::from).collect();
        assert_eq!(all, want);
        assert_eq!(state_folders(home, Some(Path::new("/elsewhere")), Path::new("/tmp"))[0], PathBuf::from("/elsewhere/.gemini"));
        assert!(!state_folders(home, None, Path::new("/tmp")).iter().any(|p| p.ends_with("C")));
    }
}
