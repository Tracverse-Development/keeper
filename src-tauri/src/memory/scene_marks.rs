//! When each keeper's scene cache was last cleared by a forget (DESK-ERASE-003), kept in a
//! small local file so it holds while the node can't be reached. A kept scene made at or before
//! the mark is never served, whatever the node or hot memory still holds; `pending` says the
//! node's copies were not all erased yet, so the next read of the node tries again.
//!
//! The file is `<app home>/scene-marks.json`: `{ "<hot key>": { "cleared": "<iso>", "pending": bool } }`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::kernel::time;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mark {
    /// When the cache was cleared (RFC 3339).
    pub cleared: String,
    /// The node may still hold scenes from before `cleared`.
    pub pending: bool,
}

fn file() -> PathBuf {
    crate::kernel::paths::app_home().join("scene-marks.json")
}

fn read_at(path: &Path) -> HashMap<String, Mark> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_at(path: &Path, marks: &HashMap<String, Mark>) {
    let written = serde_json::to_vec(marks).map_err(std::io::Error::other).and_then(|b| crate::kernel::paths::write_private(path, &b));
    if let Err(e) = written {
        crate::kernel::log::error("memory", &format!("the scene-cache mark was not saved: {e}"));
    }
}

/// One lock for the file, so two forgets at once don't lose a mark.
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn update_at(path: &Path, change: impl FnOnce(&mut HashMap<String, Mark>)) {
    let _held = LOCK.lock();
    let mut marks = read_at(path);
    change(&mut marks);
    write_at(path, &marks);
}

/// Mark `key`'s scene cache cleared now, with the node's copies still to erase.
pub fn clear(key: &str) {
    clear_at(&file(), key, &time::now_iso());
}

fn clear_at(path: &Path, key: &str, now: &str) {
    update_at(path, |m| {
        m.insert(key.to_string(), Mark { cleared: now.to_string(), pending: true });
    });
}

/// The node's copies are all erased.
pub fn settle(key: &str) {
    settle_at(&file(), key);
}

fn settle_at(path: &Path, key: &str) {
    update_at(path, |m| {
        if let Some(mark) = m.get_mut(key) {
            mark.pending = false;
        }
    });
}

/// Whether the node may still hold scenes a forget meant to erase.
pub fn pending(key: &str) -> bool {
    read_at(&file()).get(key).is_some_and(|m| m.pending)
}

/// Whether a scene made `at` must not be served: it is no newer than the last clear. A scene
/// whose time can't be read is refused once a mark exists (fail closed: it is only a cache).
pub fn stale(key: &str, at: &str) -> bool {
    stale_in(&read_at(&file()), key, at)
}

fn stale_in(marks: &HashMap<String, Mark>, key: &str, at: &str) -> bool {
    let Some(cleared) = marks.get(key).and_then(|m| time::parse_iso(&m.cleared)) else { return false };
    time::parse_iso(at).is_none_or(|t: DateTime<Utc>| t <= cleared)
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESK-ERASE-003: the mark survives a reload and refuses scenes made before it.
    #[test]
    fn a_mark_survives_a_reload_and_refuses_older_scenes() {
        let dir = std::env::temp_dir().join(format!("keeper-scene-marks-{}", std::process::id()));
        let path = dir.join("scene-marks.json");
        let _ = std::fs::remove_file(&path);
        assert!(!stale_in(&read_at(&path), "g/k", "2026-12-11T10:00:00Z"), "no mark: nothing is stale");
        clear_at(&path, "g/k", "2026-12-11T12:00:00Z");
        let marks = read_at(&path);
        assert_eq!(marks.get("g/k"), Some(&Mark { cleared: "2026-12-11T12:00:00Z".into(), pending: true }));
        assert!(stale_in(&marks, "g/k", "2026-12-11T11:59:59Z"), "made before the forget");
        assert!(stale_in(&marks, "g/k", "2026-12-11T12:00:00Z"), "made at the forget");
        assert!(stale_in(&marks, "g/k", "not a time"), "unreadable time is refused");
        assert!(!stale_in(&marks, "g/k", "2026-12-11T12:00:01Z"), "made after the forget");
        assert!(!stale_in(&marks, "g/other", "2026-12-11T11:00:00Z"), "another keeper is untouched");
        settle_at(&path, "g/k");
        assert!(!read_at(&path).get("g/k").unwrap().pending);
        assert!(stale_in(&read_at(&path), "g/k", "2026-12-11T11:00:00Z"), "settling keeps the mark");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
