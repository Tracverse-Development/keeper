//! "Cancel the tomatoes reminder", "delete my reminder to call Maya", "I don't need the dentist
//! reminder any more": a reminder ahead, found by its words, comes off the clock and out of
//! memory (the same two steps as the agenda's Delete, `actions::reminder_cancel`). Several that
//! match are listed and none is touched (FIX-0069: these words went to the list of what Keeper
//! can do).

use std::sync::OnceLock;

use regex::Regex;
use serde_json::{json, Value};

use super::super::super::{agenda, instant, Cx, Done};
use crate::kernel::{time, Result};
use crate::memory::{Record, Reminder};

const CANCEL: &str = r"(?i)^(?:please\s+)?(?:cancel|delete|remove|clear|drop|forget)\s+(?:the|my|that)\s+(?:reminder\s+(?:to|about|for)\s+(.{2,60}?)|(.{2,60}?)\s+reminder)\s*[.!]?$";

/// Words that say which reminder but are not in its text.
const FILLER: &[&str] = &["the", "a", "an", "my", "to", "about", "for", "one"];

/// `{"about"}`: the words that pick the reminder.
pub fn cancel_words(said: &str) -> Option<Value> {
    static R: OnceLock<Regex> = OnceLock::new();
    let c = instant::pattern(&R, CANCEL).captures(said.trim())?;
    let about = instant::clean(c.get(1).or_else(|| c.get(2))?.as_str());
    (!about.is_empty()).then(|| json!({ "about": about }))
}

/// The reminders whose text holds every word asked about (any case, "the" and the like aside).
fn matching<'a>(all: &'a [Reminder], about: &str) -> Vec<&'a Reminder> {
    let words: Vec<String> = about.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|w| !w.is_empty() && !FILLER.contains(&w.as_str())).collect();
    if words.is_empty() {
        return Vec::new();
    }
    all.iter()
        .filter(|r| {
            let text: Vec<String> = r.text.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).collect();
            words.iter().all(|w| text.iter().any(|t| same_word(t, w)))
        })
        .collect()
}

/// The same word, one or many ("tomato" and "tomatoes", "glass" and "glasses").
fn same_word(a: &str, b: &str) -> bool {
    let one = |w: &str| w.strip_suffix("es").filter(|s| s.len() > 2).or_else(|| w.strip_suffix('s')).unwrap_or(w).to_string();
    a == b || one(a) == one(b) || one(a) == b || a == one(b)
}

pub async fn cancel(input: &Value, cx: &Cx<'_>) -> Result<Done> {
    let about = input["about"].as_str().unwrap_or_default();
    let ahead = super::upcoming(cx).await;
    let found = matching(&ahead, about);
    let now = time::now();
    match found.as_slice() {
        [] => Ok(Done::said(format!("I can't find a reminder about {about}. Ask \"what are my reminders?\" to see them all."))),
        [one] => {
            // Not firing comes first: even if the node cannot erase it right now, it stays silent.
            cx.reminders.cancel(&one.id);
            cx.memory.client().discard(cx.memory.place(), &one.asset_name()).await?;
            let when = time::parse_iso(&one.due_at).map(|d| agenda::when_words(d, now)).unwrap_or_default();
            Ok(Done::said(format!("Done. I won't remind you to {} {when}.", one.text.trim_end_matches('.'))))
        }
        several => {
            let shown: Vec<Reminder> = several.iter().map(|r| (*r).clone()).collect();
            Ok(Done::said(format!("{} reminders match \"{about}\". Delete the one you mean here.", several.len())).showing(agenda::panel("agenda-reminders", "Which one?", agenda::rows(&[], &shown, now))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reminder_is_named_by_its_words() {
        assert_eq!(cancel_words("cancel the tomatoes reminder"), Some(json!({ "about": "tomatoes" })));
        assert_eq!(cancel_words("Delete my reminder to call Maya."), Some(json!({ "about": "call Maya" })));
        assert_eq!(cancel_words("remove the dentist reminder"), Some(json!({ "about": "dentist" })));
        for other in ["cancel my subscription", "delete the file reminder.txt now", "remind me to cancel the gym"] {
            assert_eq!(cancel_words(other), None, "{other}");
        }
    }

    #[test]
    fn every_word_asked_must_be_in_the_reminder() {
        let r = |text: &str| Reminder::new(text, "2026-12-10T14:00:00Z", "2026-12-09T08:00:00Z");
        let all = [r("water the tomatoes"), r("call the dentist"), r("call Maya")];
        assert_eq!(matching(&all, "tomatoes").len(), 1);
        assert_eq!(matching(&all, "tomato").len(), 1, "one tomato or many");
        assert_eq!(matching(&all, "call").len(), 2, "two match: both are listed, neither deleted");
        assert_eq!(matching(&all, "call Maya").len(), 1);
        assert!(matching(&all, "the").is_empty());
        assert!(matching(&all, "gym").is_empty());
    }
}
