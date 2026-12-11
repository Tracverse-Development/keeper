//! "Cancel the tomatoes reminder", "delete my reminder to call Maya", "I don't need the dentist
//! reminder any more": a reminder ahead, found by its words, comes off the clock and out of
//! memory (the same two steps as the agenda's Delete, `actions::reminder_cancel`). Several that
//! match are listed and none is touched (FIX-0069: these words went to the list of what Keeper
//! can do). "Cancel the reminder", "never mind that reminder", with no words saying which, mean
//! the one just set or just gone off, as "move it to 3" does (`recent::it`); with none of
//! those, the only one ahead, or a list to choose from (`pick`, DESK-CANCEL-UNNAMED-001).

use std::sync::OnceLock;

use regex::Regex;
use serde_json::{json, Value};

use super::super::super::{agenda, instant, Cx, Done};
use crate::kernel::{time, Result};
use crate::memory::{Record, Reminder};

const CANCEL: &str = r"(?i)^(?:please\s+)?(?:cancel|delete|remove|clear|drop|forget)\s+(?:the|my|that)\s+(?:reminder\s+(?:to|about|for)\s+(.{2,60}?)|(.{2,60}?)\s+reminder)\s*[.!]?$";

/// "Cancel the reminder", "delete that reminder", "never mind my reminder": no words saying which.
const CANCEL_IT: &str = r"(?i)^(?:please\s+)?(?:(?:cancel|delete|remove|clear|drop|forget|scrap)|never\s*mind)\s+(?:the|my|that|this)\s+reminder(?:\s+please)?\s*[.!]?$";

/// Words that say which reminder but are not in its text.
const FILLER: &[&str] = &["the", "a", "an", "my", "to", "about", "for", "one"];

/// `{"about"}`: the words that pick the reminder.
pub fn cancel_words(said: &str) -> Option<Value> {
    static IT: OnceLock<Regex> = OnceLock::new();
    if instant::pattern(&IT, CANCEL_IT).is_match(said.trim()) {
        return Some(json!({ "it": true }));
    }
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

/// Which reminder "cancel the reminder" (no words saying which) means.
#[derive(Debug)]
enum Pick {
    /// This one, still ahead.
    Cancel(Reminder),
    /// The one that just went off, with nothing of it left ahead.
    AlreadyWent(Reminder),
    /// None lately and none ahead.
    Nothing,
    /// None lately and several ahead: the person chooses.
    Choose(Vec<Reminder>),
}

/// `recent`: the reminder set or gone off lately and whether it is still set (`recent::it`);
/// `ahead`: every reminder still to come. A repeating reminder that just went off is cancelled
/// by its next time.
fn pick(recent: Option<(Reminder, bool)>, ahead: &[Reminder]) -> Pick {
    match recent {
        Some((it, still_set)) => {
            let next = ahead.iter().find(|a| a.id == it.id || (!still_set && !it.repeat.is_empty() && a.text == it.text && a.repeat == it.repeat));
            match (next, still_set) {
                (Some(next), _) => Pick::Cancel(next.clone()),
                (None, true) => Pick::Cancel(it),
                (None, false) => Pick::AlreadyWent(it),
            }
        }
        None => match ahead {
            [] => Pick::Nothing,
            [only] => Pick::Cancel(only.clone()),
            several => Pick::Choose(several.to_vec()),
        },
    }
}

pub async fn cancel(input: &Value, cx: &Cx<'_>) -> Result<Done> {
    let ahead = super::upcoming(cx).await;
    let now = time::now();
    if input["it"].as_bool().unwrap_or(false) {
        let recent = match super::recent::it(super::recent::Verb::Cancel, cx.reminders) {
            super::recent::It::Ahead(r) => Some((r, true)),
            super::recent::It::Went(r) => Some((r, false)),
            // Already cancelled moments ago: say so, never cancel some other reminder in its place.
            super::recent::It::Cancelled(gone) => return Ok(Done::said(format!("The reminder to {} is already cancelled.", gone.text.trim_end_matches('.')))),
            super::recent::It::Nothing => None,
        };
        return match pick(recent, &ahead) {
            Pick::Cancel(one) => remove(&one, cx).await,
            Pick::AlreadyWent(it) => Ok(Done::said(format!("The reminder to {} has already gone off, so there's nothing left to cancel.", it.text.trim_end_matches('.')))),
            Pick::Nothing => Ok(Done::said("You have no reminders coming up.")),
            Pick::Choose(several) => Ok(Done::said(format!("You have {} reminders coming up. Delete the one you mean here.", several.len())).showing(agenda::panel("agenda-reminders", "Which one?", agenda::rows(&[], &several, now)))),
        };
    }
    let about = input["about"].as_str().unwrap_or_default();
    let found = matching(&ahead, about);
    match found.as_slice() {
        [] => Ok(Done::said(format!("I can't find a reminder about {about}. Ask \"what are my reminders?\" to see them all."))),
        [one] => remove(one, cx).await,
        several => {
            let shown: Vec<Reminder> = several.iter().map(|r| (*r).clone()).collect();
            Ok(Done::said(format!("{} reminders match \"{about}\". Delete the one you mean here.", several.len())).showing(agenda::panel("agenda-reminders", "Which one?", agenda::rows(&[], &shown, now))))
        }
    }
}

/// Take one reminder off the clock and out of memory, and say so.
async fn remove(one: &Reminder, cx: &Cx<'_>) -> Result<Done> {
    // Not firing comes first: even if the node cannot erase it right now, it stays silent. If it
    // went off while this was being looked up, say so rather than "I won't remind you".
    if cx.reminders.cancel(&one.id) == super::clock::Cancelled::AlreadyWent {
        return Ok(Done::said(went_off_words(one)));
    }
    cx.memory.client().discard(cx.memory.place(), &one.asset_name()).await?;
    let when = time::parse_iso(&one.due_at).map(|d| agenda::when_words(d, time::now())).unwrap_or_default();
    Ok(Done::said(format!("Done. I won't remind you to {} {when}.", one.text.trim_end_matches('.'))))
}

/// What a cancel that came too late says: it went off; a repeating one won't come round again
/// unless its next time was already set (then that one is still listed, to delete).
fn went_off_words(one: &Reminder) -> String {
    let text = one.text.trim_end_matches('.');
    if one.repeat.is_empty() {
        format!("The reminder to {text} went off just now, so there's nothing left to cancel.")
    } else {
        format!("The reminder to {text} went off just now. If its next time is already set, it's in your reminders to delete.")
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
        for other in ["cancel my subscription", "delete the file reminder.txt now", "remind me to cancel the gym", "cancel it", "never mind"] {
            assert_eq!(cancel_words(other), None, "{other}");
        }
    }

    // DESK-CANCEL-UNNAMED-001
    #[test]
    fn no_words_saying_which_means_the_one_just_set_or_gone_off() {
        for it in ["cancel the reminder", "Cancel that reminder.", "please delete my reminder", "never mind the reminder", "Nevermind that reminder!", "remove this reminder please"] {
            assert_eq!(cancel_words(it), Some(json!({ "it": true })), "{it}");
        }
        let r = |text: &str, due: &str| Reminder::new(text, due, "2026-12-09T08:00:00Z");
        let stretch = r("stretch", "2026-12-11T10:00:00Z");
        let dentist = r("call the dentist", "2026-12-12T09:00:00Z");
        let ahead = [stretch.clone(), dentist.clone()];
        assert!(matches!(pick(Some((dentist.clone(), true)), &ahead), Pick::Cancel(r) if r.id == dentist.id), "just set: that one, not the first ahead");
        let gone = r("water the tomatoes", "2026-12-11T08:00:00Z");
        assert!(matches!(pick(Some((gone.clone(), false)), &ahead), Pick::AlreadyWent(r) if r.id == gone.id), "gone off, nothing of it ahead");
        let daily = Reminder { repeat: "daily".into(), ..gone.clone() };
        let tomorrow = Reminder { id: "next".into(), due_at: "2026-12-12T08:00:00Z".into(), ..daily.clone() };
        assert!(matches!(pick(Some((daily, false)), &[stretch.clone(), tomorrow.clone()]), Pick::Cancel(r) if r.id == "next"), "a repeating one is cancelled by its next time");
        assert!(matches!(pick(None, &[stretch.clone()]), Pick::Cancel(r) if r.id == stretch.id), "the only one ahead");
        assert!(matches!(pick(None, &ahead), Pick::Choose(v) if v.len() == 2), "several: the person chooses");
        assert!(matches!(pick(None, &[]), Pick::Nothing));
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
