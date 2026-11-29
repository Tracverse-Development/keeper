//! Understanding more words with no mind: the step before the instant answer gives up and the
//! turn goes to the keeper's mind (`assistant::source`, step 1). Chain of Responsibility, each
//! link tried only when the ones before it found nothing, and each one ends in the abilities' own
//! whole phrasings (`sdk::instant`), so nothing here can run what the person's words could not:
//!
//! 1. the words as said (`sdk::instant::asked`)
//! 2. learned: the same words the mind already answered twice with one look (`misses`)
//! 3. a follow-up on the last answer: "and tomorrow?", "what about London?" (`followup`)
//! 4. a near miss: fillers, contractions and typos taken out, then the phrasings again (`near_miss`)
//! 5. a chain: "add the seed swap to my calendar tomorrow at 10am and remind me an hour before",
//!    every part an instant ask, or none of it is (`chain`)
//!
//! `note` keeps the last answered ask per keeper (in memory, for `RECENT`), for the follow-ups.

mod chain;
mod followup;
pub mod misses;
mod near_miss;

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant as Clock};

use serde_json::Value;

use crate::keepers::kit::roles::Role;
use crate::sdk::{instant, registry, Ability, Instant};

/// How long "and tomorrow?" is about the last answer.
const RECENT: Duration = Duration::from_secs(10 * 60);

/// One ability the words ask for, with its input.
pub type Ask = (&'static Ability, Value);

/// The last ask answered for a keeper: its words, its ability and input.
#[derive(Debug, Clone)]
pub struct Last {
    pub said: String,
    pub skill: String,
    pub input: Value,
}

static LAST: LazyLock<Mutex<HashMap<String, (Clock, Last)>>> = LazyLock::new(Mutex::default);

/// Keeps what `keeper` was just asked and how it was answered (one ability), for follow-ups.
pub fn note(keeper: &str, said: &str, skill: &str, input: &Value) {
    if let Ok(mut last) = LAST.lock() {
        last.insert(keeper.to_string(), (Clock::now(), Last { said: said.to_string(), skill: skill.to_string(), input: input.clone() }));
    }
}

fn last(keeper: &str) -> Option<Last> {
    LAST.lock().ok()?.get(keeper).filter(|(at, _)| at.elapsed() < RECENT).map(|(_, l)| l.clone())
}

/// Whether `mode` offers `ability` to the person's words: an instant-only one always; any
/// other only where the mode lists it (the same rule as `sdk::instant::asked`).
fn offered(ability: &Ability, mode: &Role) -> bool {
    matches!(ability.instant, Instant::Only(_)) || mode.allows(ability.id)
}

/// The ability and input `skill` names, when this system has it and the mode offers it.
fn request(skill: &str, input: Value, mode: &Role) -> Option<Ask> {
    registry::find(skill).filter(|a| offered(a, mode)).map(|a| (a, input))
}

/// The words as said, or with their near misses taken out.
fn one(said: &str, mode: &Role) -> Option<Ask> {
    instant::asked(said, mode).or_else(|| near_miss::corrected(said).and_then(|fixed| instant::asked(&fixed, mode)))
}

/// What the words ask for with no mind (one ask, or a chain of up to `chain::MOST`), or None:
/// the words are for the mind. `keeper`: whose last answer a follow-up is about.
pub fn asked(said: &str, mode: &Role, keeper: &str) -> Option<Vec<Ask>> {
    let said = said.trim();
    if let Some(ask) = instant::asked(said, mode) {
        return Some(vec![ask]);
    }
    if let Some((skill, input)) = misses::learned(said) {
        if let Some(ask) = request(&skill, input, mode) {
            return Some(vec![ask]);
        }
    }
    if let Some(follow) = last(keeper).and_then(|l| followup::follow(said, &l)) {
        let ask = match follow {
            followup::Follow::Said(words) => one(&words, mode),
            followup::Follow::Input(skill, input) => request(&skill, input, mode),
        };
        if let Some(ask) = ask {
            return Some(vec![ask]);
        }
    }
    if let Some(ask) = near_miss::corrected(said).and_then(|fixed| instant::asked(&fixed, mode)) {
        return Some(vec![ask]);
    }
    chain::asks(said, mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keepers::kit::roles;

    fn ids(said: &str, keeper: &str) -> Option<Vec<&'static str>> {
        asked(said, &roles::get("assistant"), keeper).map(|asks| asks.iter().map(|(a, _)| a.id).collect())
    }

    #[test]
    fn a_follow_up_is_about_the_last_answer_only() {
        assert_eq!(ids("and tomorrow?", "nobody"), None, "nothing was asked before");
        note("k-follow", "what's the weather in Tokyo", "weather", &serde_json::json!({ "place": "Tokyo" }));
        let (ability, input) = asked("and tomorrow?", &roles::get("assistant"), "k-follow").unwrap().remove(0);
        assert_eq!((ability.id, input), ("weather", serde_json::json!({ "place": "Tokyo", "when": "tomorrow" })));
        let (_, input) = asked("what about London?", &roles::get("assistant"), "k-follow").unwrap().remove(0);
        assert_eq!(input, serde_json::json!({ "place": "London" }));
    }

    #[test]
    fn near_misses_and_chains_end_in_whole_phrasings() {
        assert_eq!(ids("hey, can you tell me what's my battery for me?", "k"), Some(vec!["battery"]));
        assert_eq!(ids("whats the wether in Tokyo", "k"), Some(vec!["weather"]));
        assert_eq!(ids("What's 17 times 23?", "k"), Some(vec!["calculate"]), "found by the release smoke");
        assert_eq!(ids("tell me a story about the weather", "k"), None, "a near miss still has to be a whole phrasing");
        assert_eq!(ids("what's my battery and turn on dark mode", "k"), Some(vec!["battery", "dark-mode"]));
        assert_eq!(ids("what's my battery and tell me a joke", "k"), None, "one part for the mind: all of it is");
    }
}
