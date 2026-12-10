//! The whole phrasings that rename, move or trash one named file with no mind (FIX-0069: these
//! went to the list of what Keeper can do). Each names the file AND the main folder it is in, and
//! is taken only when that file is really there; anything else goes to the mind.
//!
//!   rename-file  "rename brochure-draft.txt in Downloads to brochure.txt"
//!   move-file    "move old-list.txt from my Desktop to Documents"
//!   trash-file   "trash the Old stuff folder on my Desktop", "delete notes.txt from Downloads"

use std::path::PathBuf;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::{json, Value};

use super::super::super::instant;
use super::find::known;

/// A main folder by its everyday name, as the patterns below write it.
macro_rules! place {
    () => {
        r"(?:my\s+|the\s+)?(downloads|documents|desktop|pictures|photos|music|movies|videos)(?:\s+folder)?"
    };
}

const RENAME: &str = concat!(r"(?i)^(?:please\s+)?rename\s+(?:the\s+)?(.{1,80}?)(?:\s+(?:file|folder))?\s+(?:in|on|from)\s+", place!(), r"\s+to\s+(.{1,80}?)\s*[.!]?$");
const MOVE: &str = concat!(r"(?i)^(?:please\s+)?move\s+(?:the\s+)?(.{1,80}?)(?:\s+(?:file|folder))?\s+(?:from|in|on)\s+", place!(), r"\s+(?:to|into)\s+", place!(), r"\s*[.!]?$");
const TRASH: &str = concat!(r"(?i)^(?:please\s+)?(?:trash|delete|bin|throw\s+away|get\s+rid\s+of)\s+(?:the\s+)?(.{1,80}?)(?:\s+(?:file|folder))?\s+(?:in|on|from)\s+", place!(), r"\s*[.!]?$");

/// The file named, inside the main folder named, when it is there.
fn there(name: &str, place: &str) -> Option<PathBuf> {
    inside(&known(place)?, name)
}

/// `name` inside `folder` when it is there: one plain name, never a path or a hidden file.
fn inside(folder: &std::path::Path, name: &str) -> Option<PathBuf> {
    let name = instant::clean(name);
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return None;
    }
    let path = folder.join(&name);
    path.exists().then_some(path)
}

fn shown(path: &std::path::Path) -> String {
    path.display().to_string()
}

pub fn rename_words(said: &str) -> Option<Value> {
    static R: OnceLock<Regex> = OnceLock::new();
    let c = instant::pattern(&R, RENAME).captures(said.trim())?;
    Some(json!({ "path": shown(&there(&c[1], &c[2])?), "name": instant::clean(&c[3]) }))
}

pub fn move_words(said: &str) -> Option<Value> {
    static R: OnceLock<Regex> = OnceLock::new();
    let c = instant::pattern(&R, MOVE).captures(said.trim())?;
    Some(json!({ "path": shown(&there(&c[1], &c[2])?), "to": shown(&known(&c[3])?) }))
}

pub fn trash_words(said: &str) -> Option<Value> {
    static R: OnceLock<Regex> = OnceLock::new();
    let c = instant::pattern(&R, TRASH).captures(said.trim())?;
    Some(json!({ "path": shown(&there(&c[1], &c[2])?) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captured(pattern: &str, said: &str) -> Vec<String> {
        let c = Regex::new(pattern).unwrap().captures(said).expect(said);
        c.iter().skip(1).flatten().map(|m| m.as_str().to_string()).collect()
    }

    #[test]
    fn each_phrasing_names_the_file_and_its_folder() {
        assert_eq!(captured(RENAME, "rename brochure-draft.txt in Downloads to brochure.txt"), ["brochure-draft.txt", "Downloads", "brochure.txt"]);
        assert_eq!(captured(MOVE, "move old-list.txt from my Desktop to Documents"), ["old-list.txt", "Desktop", "Documents"]);
        assert_eq!(captured(TRASH, "trash the Old stuff folder on my Desktop"), ["Old stuff", "Desktop"]);
        assert_eq!(captured(TRASH, "delete notes.txt from Downloads."), ["notes.txt", "Downloads"]);
        assert!(Regex::new(RENAME).unwrap().captures("rename my band to The Keepers").is_none());
    }

    // In a folder of the test's own: the person's real folders are never touched by a test.
    #[test]
    fn only_a_file_that_is_there_is_taken() {
        let folder = std::env::temp_dir().join(format!("keeper-words-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("old-list.txt"), "x").unwrap();
        let found = inside(&folder, "old-list.txt.");
        let missing = inside(&folder, "new-list.txt");
        let climbing = inside(&folder, "../etc");
        let hidden = inside(&folder, ".ssh");
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(found.unwrap().ends_with("old-list.txt"));
        assert_eq!((missing, climbing, hidden), (None, None, None));
    }
}
