//! The fence around a talking turn (DESK-READ-ENGINES-001): an engine that may not act still
//! READS, so Codex and Gemini are kept out of Keeper's own places (its app folder with settings
//! and keys, every memory node home with the node's token) by the operating system's sandbox,
//! not by asking them nicely. Only the engine's quiet workspace inside the app folder stays open.
//!
//! Each engine gets the fence in the form its own sandbox understands:
//! - Codex: a permissions profile (`-c permissions.keeper.filesystem={…}` + `default_permissions`),
//!   which Codex's seatbelt applies to every command it runs: the whole disk readable, Keeper's
//!   places `none`, the workspace `read`, nothing writable, no network.
//! - Gemini: the whole CLI runs inside macOS `sandbox-exec` with a profile denying Keeper's places
//!   (Gemini's own sandbox is switched off with `GEMINI_SANDBOX=false`, because a sandbox cannot
//!   start inside another one).
//!
//! Paths are written in their real form (`/tmp` → `/private/tmp`), because the sandbox matches
//! the real path a file is opened by; a symlink into a fenced place is refused too.

use std::path::{Path, PathBuf};

/// The permissions profile Keeper names for Codex (any name not starting with `:`).
const CODEX_PROFILE: &str = "keeper";

/// The places one talking turn is kept out of, and the one folder inside them it may use.
#[derive(Debug, Clone)]
pub struct Fence {
    pub closed: Vec<PathBuf>,
    pub workspace: PathBuf,
}

impl Fence {
    /// Keeper's own places on this computer (the same list the keep hook guards: `keep_hook`).
    pub fn here(workspace: &Path) -> Self {
        Self::around(&crate::brain::keep_hook::protected(), workspace)
    }

    /// A fence closing `places` but leaving `workspace` open, every path in its real form.
    pub fn around(places: &[PathBuf], workspace: &Path) -> Self {
        let mut closed: Vec<PathBuf> = places.iter().map(|p| real(p)).collect();
        closed.sort();
        closed.dedup();
        Self { closed, workspace: real(workspace) }
    }

    /// Codex's arguments: the permissions profile, chosen as the default for this run.
    pub fn codex_args(&self) -> Vec<String> {
        let mut table = vec![format!("{}=\"read\"", quoted(":root"))];
        table.extend(self.closed.iter().map(|p| format!("{}=\"none\"", quoted(&p.display().to_string()))));
        table.push(format!("{}=\"read\"", quoted(&self.workspace.display().to_string())));
        vec![
            "-c".into(),
            format!("permissions.{CODEX_PROFILE}.filesystem={{{}}}", table.join(",")),
            "-c".into(),
            format!("default_permissions=\"{CODEX_PROFILE}\""),
        ]
    }

    /// The `sandbox-exec` profile: writing is refused everywhere except `writable` (the folders
    /// the engine keeps its own state in) and the workspace; reading is allowed except in a fenced
    /// place; the workspace is opened again at the end (the last matching rule wins). Network and
    /// system services stay as they are (the engine needs its provider and the keychain).
    pub fn seatbelt_profile(&self, writable: &[PathBuf]) -> String {
        let mut p = String::from("(version 1)\n(allow default)\n(deny file-write* (subpath \"/\"))\n");
        for place in writable.iter().map(|w| real(w)) {
            p.push_str(&format!("(allow file-write* (subpath {}))\n", scheme(&place)));
        }
        for place in &self.closed {
            p.push_str(&format!("(deny file-read* file-write* (subpath {}))\n", scheme(place)));
        }
        p.push_str(&format!("(allow file-read* file-write* (subpath {}))\n", scheme(&self.workspace)));
        p
    }
}

/// `path` with every link resolved; a place that does not exist yet keeps its resolved parent.
fn real(path: &Path) -> PathBuf {
    if let Ok(r) = std::fs::canonicalize(path) {
        return r;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if parent != path => real(parent).join(name),
        _ => path.to_path_buf(),
    }
}

/// A TOML basic string (JSON's escaping is a subset TOML reads the same way).
fn quoted(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// A sandbox-profile (Scheme) string literal.
fn scheme(path: &Path) -> String {
    format!("\"{}\"", path.display().to_string().replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fence() -> Fence {
        Fence::around(&[PathBuf::from("/nowhere/Keeper"), PathBuf::from("/nowhere/.dkg")], Path::new("/nowhere/Keeper/workspace"))
    }

    // DESK-READ-ENGINES-001
    #[test]
    fn codex_gets_a_profile_that_closes_keepers_places_and_opens_the_workspace() {
        let a = fence().codex_args();
        assert_eq!(a[0], "-c");
        assert_eq!(a[1], r#"permissions.keeper.filesystem={":root"="read","/nowhere/.dkg"="none","/nowhere/Keeper"="none","/nowhere/Keeper/workspace"="read"}"#);
        assert_eq!(a[2..], ["-c", "default_permissions=\"keeper\""]);
    }

    #[test]
    fn the_seatbelt_profile_denies_each_place_then_opens_the_workspace_last() {
        let p = fence().seatbelt_profile(&[PathBuf::from("/nowhere/.gemini")]);
        assert!(p.starts_with("(version 1)\n(allow default)\n(deny file-write* (subpath \"/\"))\n(allow file-write* (subpath \"/nowhere/.gemini\"))\n"));
        // Keeper's places are closed after the writable list, so listing one cannot reopen it.
        assert!(p.find("(allow file-write* (subpath \"/nowhere/.gemini\"))").unwrap() < p.find("(deny file-read* file-write* (subpath \"/nowhere/Keeper\"))").unwrap());
        assert!(p.contains("(deny file-read* file-write* (subpath \"/nowhere/Keeper\"))"));
        assert!(p.contains("(deny file-read* file-write* (subpath \"/nowhere/.dkg\"))"));
        assert!(p.trim_end().ends_with("(allow file-read* file-write* (subpath \"/nowhere/Keeper/workspace\"))"));
    }

    #[test]
    fn paths_are_written_in_their_real_form_and_quotes_cannot_break_out() {
        let tmp = std::env::temp_dir().join(format!("keeper-fence-{}", std::process::id()));
        std::fs::create_dir_all(tmp.join("real")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(tmp.join("real"), tmp.join("link")).unwrap();
        let f = Fence::around(&[tmp.join("link"), tmp.join("link/not-yet")], &tmp.join("real"));
        let real = std::fs::canonicalize(tmp.join("real")).unwrap();
        assert_eq!(f.closed, vec![real.clone(), real.join("not-yet")]);
        std::fs::remove_dir_all(&tmp).unwrap();

        let odd = Fence::around(&[PathBuf::from("/a\"b\\c")], Path::new("/w"));
        assert!(odd.seatbelt_profile(&[]).contains(r#"(subpath "/a\"b\\c")"#));
        assert!(odd.codex_args()[1].contains(r#""/a\"b\\c"="none""#));
    }

    /// The real sandbox: a profile built here keeps `cat` out of a fenced folder, through a
    /// symlink too, and still lets it read the workspace inside it (macOS only).
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_refuses_a_fenced_read_and_allows_the_workspace() {
        let tmp = std::env::temp_dir().join(format!("keeper-fence-live-{}", std::process::id()));
        let home = tmp.join("home");
        std::fs::create_dir_all(home.join("workspace")).unwrap();
        std::fs::write(home.join("token"), "secret").unwrap();
        std::fs::write(home.join("workspace/note"), "ok").unwrap();
        std::os::unix::fs::symlink(home.join("token"), tmp.join("link")).unwrap();
        let state = tmp.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let profile = Fence::around(&[home.clone()], &home.join("workspace")).seatbelt_profile(&[state.clone()]);
        let runner = crate::platform::sandbox_runner().expect("every Mac has sandbox-exec");
        let cat = |p: &Path| std::process::Command::new(&runner).args(["-p", &profile, "/bin/cat"]).arg(p).output().unwrap();
        assert!(!cat(&home.join("token")).status.success());
        assert!(!cat(&tmp.join("link")).status.success());
        let ok = cat(&home.join("workspace/note"));
        assert_eq!(String::from_utf8_lossy(&ok.stdout), "ok");
        // Writing: only the engine's own state folder and the workspace (G16.2).
        let touch = |p: &Path| std::process::Command::new(&runner).args(["-p", &profile, "/bin/sh", "-c", ": > \"$0\""]).arg(p).status().unwrap().success();
        assert!(touch(&state.join("written")));
        assert!(touch(&home.join("workspace/written")));
        assert!(!touch(&tmp.join("elsewhere")));
        assert!(!tmp.join("elsewhere").exists());
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    /// The arguments Codex is given, applied by Codex's own sandbox (`codex sandbox` runs a
    /// command under the same rules `codex exec` uses, with no sign-in): a fenced read fails, the
    /// workspace reads, nothing writes. Runs where Codex is installed; says so where it is not.
    #[cfg(target_os = "macos")]
    #[test]
    fn codex_applies_the_fence_to_the_commands_it_runs() {
        let Some(codex) = crate::kernel::programs::find("codex") else {
            eprintln!("codex not installed: the Codex fence was not run live");
            return;
        };
        let tmp = std::env::temp_dir().join(format!("keeper-fence-codex-{}", std::process::id()));
        let home = tmp.join("home");
        std::fs::create_dir_all(home.join("workspace")).unwrap();
        std::fs::write(home.join("token"), "secret").unwrap();
        std::fs::write(home.join("workspace/note"), "ok").unwrap();
        let fence = Fence::around(&[home.clone()], &home.join("workspace"));
        let sh = |script: String| {
            let mut a = vec!["sandbox".to_string()];
            a.extend(fence.codex_args());
            a.extend(["--".into(), "/bin/sh".into(), "-c".into(), script]);
            std::process::Command::new(&codex).args(&a).current_dir(&fence.workspace).output().unwrap()
        };
        let token = sh(format!("cat '{}'", home.join("token").display()));
        assert!(!String::from_utf8_lossy(&token.stdout).contains("secret"), "{}", String::from_utf8_lossy(&token.stderr));
        assert_eq!(String::from_utf8_lossy(&sh("cat note".into()).stdout), "ok");
        sh("echo x > written".into());
        assert!(!home.join("workspace/written").exists());
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
