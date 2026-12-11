//! Keeper's own log: what went wrong, kept on this computer only (`keeper.log` in the app's
//! folder, 0600, rotated at 1 MB with one older file kept), so a failure is never silent and
//! can be handed to support in one copy (`support_report`). Lines carry the area and a sentence;
//! never a message the person wrote, a fact, a key or a file's contents.

use std::io::Write;
use std::sync::Mutex;

use super::paths;

const MAX_BYTES: u64 = 1024 * 1024;
static WRITING: Mutex<()> = Mutex::new(());

fn folder() -> std::path::PathBuf {
    paths::app_home()
}

/// One line, already safe to keep: control characters removed, at most 400 characters.
pub fn clean(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(400).collect::<String>().trim().to_string()
}

/// Note something that went wrong in `area` ("node", "turn", "update", "panic").
pub fn error(area: &str, what: &str) {
    write_in(&folder(), &format!("{} [{}] {}\n", super::time::now_iso(), clean(area), clean(what)));
}

/// Append one line to `dir`'s log, rolling it to `keeper.log.1` first when it is past 1 MB.
/// A panic elsewhere while a line was being written must not silence the log for good, so a
/// poisoned lock is taken anyway (the guarded data is `()`); a missing folder is made; the file
/// is created owner-only at open, never readable by others even for a moment (FIX-0091).
fn write_in(dir: &std::path::Path, line: &str) {
    let _held = WRITING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = dir.join("keeper.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(&path, path.with_extension("log.1"));
    }
    let _ = std::fs::create_dir_all(dir);
    let mut open = std::fs::OpenOptions::new();
    open.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600);
    }
    if let Ok(mut f) = open.open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// The last `n` lines of the log (oldest first), reaching back into `keeper.log.1` when the
/// current file holds fewer (right after a roll it holds one line, and the support report would
/// show almost nothing). Bytes that are not UTF-8 are replaced, never the reason for an empty tail.
pub fn tail(n: usize) -> Vec<String> {
    tail_in(&folder(), n)
}

fn tail_in(dir: &std::path::Path, n: usize) -> Vec<String> {
    let read = |name: &str| std::fs::read(dir.join(name)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let (older, current) = (read("keeper.log.1"), read("keeper.log"));
    let lines: Vec<&str> = older.lines().chain(current.lines()).collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

/// Every panic is written to the log before the process ends (no crash goes unrecorded).
pub fn catch_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic".into());
        error("panic", &format!("{what} at {place}"));
        before(info);
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_is_one_line_and_short() {
        assert_eq!(super::clean("node\nanswered 503\u{7}"), "node answered 503");
        assert_eq!(super::clean(&"x".repeat(900)).chars().count(), 400);
    }

    use super::{tail_in, write_in, MAX_BYTES};

    /// A fresh folder per test, so tests never share a log or touch KEEPER_HOME.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("keeper-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    // FIX-0091: the log rolls to keeper.log.1 past 1 MB and a later roll replaces it.
    #[test]
    fn the_log_rolls_past_one_mb_and_keeps_one_older_file() {
        let dir = scratch("roll");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("keeper.log"), "a\n".repeat(MAX_BYTES as usize / 2 + 1)).unwrap();
        write_in(&dir, "after the roll\n");
        assert!(std::fs::metadata(dir.join("keeper.log.1")).unwrap().len() > MAX_BYTES);
        assert_eq!(std::fs::read_to_string(dir.join("keeper.log")).unwrap(), "after the roll\n");
        std::fs::write(dir.join("keeper.log"), "b\n".repeat(MAX_BYTES as usize / 2 + 1)).unwrap();
        write_in(&dir, "second roll\n");
        assert!(std::fs::read_to_string(dir.join("keeper.log.1")).unwrap().starts_with("b\n"), "the newer file replaced the older one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // FIX-0091: a new log is owner-only, and a missing folder is made rather than the line lost.
    #[cfg(unix)]
    #[test]
    fn a_new_log_is_owner_only_and_its_folder_is_made() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("mode").join("not-yet-made");
        write_in(&dir, "first\n");
        let mode = std::fs::metadata(dir.join("keeper.log")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    // FIX-0091: tail gives the last lines oldest first, reaching into keeper.log.1 after a roll,
    // and bytes that are not UTF-8 don't empty it.
    #[test]
    fn the_tail_is_the_last_lines_across_a_roll() {
        let dir = scratch("tail");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("keeper.log"), "1\n2\n3\n4\n5\n").unwrap();
        assert_eq!(tail_in(&dir, 3), ["3", "4", "5"]);
        assert_eq!(tail_in(&dir, 10).len(), 5);
        std::fs::rename(dir.join("keeper.log"), dir.join("keeper.log.1")).unwrap();
        std::fs::write(dir.join("keeper.log"), b"6 \xff\n").unwrap();
        assert_eq!(tail_in(&dir, 3), ["4", "5", "6 \u{fffd}"]);
        assert!(tail_in(&scratch("empty"), 5).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
