//! Learning from misses: an ask the instant answers did not know, that the mind answered by
//! running exactly one ability, is kept in a small private file on this Mac
//! (`asks-for-the-mind.jsonl` in Keeper's folder, at most `KEPT`, never sent anywhere). Two uses:
//!
//! - the person (and whoever improves Keeper's phrasings) can see them: "what did you have to
//!   think about" (`core` pack, `asks-for-the-mind`), and clear them;
//! - the very same words answered `TWICE` the same way by a look or an opening (never a change,
//!   never the calendar or memory) are answered at once next time, with that input (`learned`).

use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::sdk::Access;

/// The most asks kept (the oldest go first).
pub const KEPT: usize = 300;
/// How many identical answers make an ask learned.
const TWICE: usize = 2;

/// One ask the mind answered with one ability.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Miss {
    pub said: String,
    pub skill: String,
    pub input: Value,
    pub at: String,
}

static KEPT_ASKS: LazyLock<Mutex<Option<Vec<Miss>>>> = LazyLock::new(Mutex::default);

fn file() -> std::path::PathBuf {
    crate::kernel::paths::app_home().join("asks-for-the-mind.jsonl")
}

/// The words as compared: lower case, single spaces, no closing punctuation.
pub fn plain(said: &str) -> String {
    crate::sdk::instant::clean(&said.to_lowercase()).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn with_kept<T>(f: impl FnOnce(&mut Vec<Miss>) -> T) -> Option<T> {
    let mut kept = KEPT_ASKS.lock().ok()?;
    // Tests never read or write the person's own file.
    let read = || if cfg!(test) { Vec::new() } else { std::fs::read_to_string(file()).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect() };
    let list = kept.get_or_insert_with(read);
    Some(f(list))
}

fn save(list: &[Miss]) {
    if cfg!(test) {
        return;
    }
    let text: String = list.iter().filter_map(|m| serde_json::to_string(m).ok()).map(|l| l + "\n").collect();
    let _ = crate::kernel::paths::write_private(&file(), text.as_bytes());
}

/// Keeps an ask the mind answered by running `skill` with `input` (its only ability).
pub fn note(said: &str, skill: &str, input: &Value) {
    let miss = Miss { said: plain(said), skill: skill.to_string(), input: input.clone(), at: crate::kernel::time::now_iso() };
    if miss.said.is_empty() || miss.said.chars().count() > 200 {
        return;
    }
    with_kept(|list| {
        list.push(miss);
        let over = list.len().saturating_sub(KEPT);
        list.drain(..over);
        save(list);
    });
}

/// The asks kept, newest first.
pub fn recent() -> Vec<Miss> {
    with_kept(|list| list.iter().rev().cloned().collect()).unwrap_or_default()
}

/// Forgets every ask kept.
pub fn clear() {
    with_kept(|list| {
        list.clear();
        save(list);
    });
}

/// The ability and input these exact words were answered with `TWICE` or more, every time the
/// same way, when that ability only looks or opens.
pub fn learned(said: &str) -> Option<(String, Value)> {
    let said = plain(said);
    let same: Vec<Miss> = with_kept(|list| list.iter().filter(|m| m.said == said).cloned().collect())?;
    learned_from(&same)
}

fn learned_from(same: &[Miss]) -> Option<(String, Value)> {
    let first = same.first()?;
    let agree = same.len() >= TWICE && same.iter().all(|m| m.skill == first.skill && m.input == first.input);
    let safe = crate::sdk::registry::find(&first.skill).is_some_and(|a| matches!(a.access, Access::Look | Access::Open));
    (agree && safe).then(|| (first.skill.clone(), first.input.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn miss(skill: &str, input: Value) -> Miss {
        Miss { said: "pull up the bbc".into(), skill: skill.into(), input, at: String::new() }
    }

    #[test]
    fn the_same_words_answered_twice_the_same_way_by_a_look_are_learned() {
        let bbc = json!({ "url": "https://www.bbc.co.uk" });
        assert_eq!(learned_from(&[miss("open-website", bbc.clone())]), None, "once is not enough");
        assert_eq!(learned_from(&[miss("open-website", bbc.clone()), miss("open-website", bbc.clone())]), Some(("open-website".into(), bbc.clone())));
        assert_eq!(learned_from(&[miss("open-website", bbc.clone()), miss("open-website", json!({ "url": "https://bbc.com" }))]), None, "answered two ways: not sure");
        assert_eq!(learned_from(&[miss("dark-mode", json!({ "on": true })), miss("dark-mode", json!({ "on": true }))]), None, "a change is always the mind's to decide");
        assert_eq!(learned_from(&[miss("add-event", json!({})), miss("add-event", json!({}))]), None, "the calendar too");
        assert_eq!(plain("  Pull up   the BBC. "), "pull up the bbc");
    }
}
