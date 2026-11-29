//! The download heads-up: when a file finishes arriving in the person's Downloads folder, the
//! keeper says so ("Your download finished: report.pdf."). Settings: `download_heads_up`.
//!
//! A browser writes a download under a temporary name (`.crdownload`, `.download`, `.part`) and
//! renames it when it is done, so a NEW finished name is a finished download. The first look only
//! learns what is already there (nothing is said for old files), and the folder's names stay in
//! memory: nothing is written or sent.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use super::super::super::watch::{Notice, Watch};
use crate::state::AppState;

/// The watch, listed in `registry::WATCHES`.
pub const DOWNLOADS: Watch = Watch { id: "download-finished", every: Duration::from_secs(10), tick: |app| Box::pin(look(app)) };

/// Names a browser gives a download still arriving.
const ARRIVING: [&str; 6] = [".crdownload", ".download", ".part", ".partial", ".tmp", ".opdownload"];
/// More finished at once than this are said as a count.
const NAMED: usize = 3;

/// The names seen last time (None until the first look).
static SEEN: LazyLock<Mutex<Option<HashSet<String>>>> = LazyLock::new(Mutex::default);

/// A finished file's name: not hidden, not still arriving.
fn finished(name: &str) -> bool {
    let lower = name.to_lowercase();
    !name.starts_with('.') && !ARRIVING.iter().any(|end| lower.ends_with(end))
}

/// The finished names in `now` that were not in `before`, sorted.
pub fn arrived(before: &HashSet<String>, now: &HashSet<String>) -> Vec<String> {
    let mut new: Vec<String> = now.iter().filter(|n| finished(n) && !before.contains(*n)).cloned().collect();
    new.sort();
    new
}

/// "Your download finished: report.pdf." / "3 downloads finished: a, b and c." / "5 downloads finished."
pub fn line(names: &[String]) -> Option<String> {
    Some(match names {
        [] => return None,
        [one] => format!("Your download finished: {one}."),
        many if many.len() <= NAMED => {
            let (last, rest) = many.split_last()?;
            format!("{} downloads finished: {} and {last}.", many.len(), rest.join(", "))
        }
        many => format!("{} downloads finished.", many.len()),
    })
}

async fn look(app: &AppHandle) -> Vec<Notice> {
    if !app.state::<AppState>().settings().download_heads_up {
        return Vec::new();
    }
    let Some(folder) = dirs::download_dir() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let now: HashSet<String> = entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    let Ok(mut seen) = SEEN.lock() else { return Vec::new() };
    let new = seen.as_ref().map(|before| arrived(before, &now)).unwrap_or_default();
    *seen = Some(now);
    line(&new).map(|l| vec![Notice::new(l, "download")]).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> HashSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_new_finished_name_is_a_finished_download() {
        let before = set(&["old.pdf", "report.pdf.crdownload"]);
        assert_eq!(arrived(&before, &set(&["old.pdf", "report.pdf.crdownload"])), Vec::<String>::new(), "still arriving");
        assert_eq!(arrived(&before, &set(&["old.pdf", "report.pdf"])), vec!["report.pdf".to_string()], "renamed when done");
        assert!(arrived(&set(&[]), &set(&[".DS_Store", "movie.mp4.download", "x.part"])).is_empty());
    }

    #[test]
    fn one_a_few_or_many_downloads_in_one_line() {
        assert_eq!(line(&[]), None);
        assert_eq!(line(&["a.pdf".into()]).unwrap(), "Your download finished: a.pdf.");
        assert_eq!(line(&["a".into(), "b".into(), "c".into()]).unwrap(), "3 downloads finished: a, b and c.");
        assert_eq!(line(&["a".into(), "b".into(), "c".into(), "d".into()]).unwrap(), "4 downloads finished.");
    }
}
