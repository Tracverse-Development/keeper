//! Instant answers: requests that need no AI at all, answered in well under a second and still
//! shown on the Stage. Each one is an ability that declares its own phrasings ([`Instant`] on
//! the ability), so the fast path is not a second system: one ability is one entry, whether the
//! mind asks for it or the person's words do.
//!
//! [`asked`] tries every ability this system offers, in registry order, and returns the first
//! one whose words match (an `Instant::Also` ability only where the mode offers it; an
//! `Instant::Only` one in every mode). The turn then runs it through `registry::run`: the same
//! input checks, the same `Done`, the same panels (`assistant::source`, step 1 of the chain).
//!
//! Matching is conservative: a whole phrasing ("find MY …", "what's my battery"), never a
//! keyword, so anything else goes on to the keeper's mind. Where two abilities' words could
//! overlap, the registry order decides (the table test pins the representative phrasings).
//!
//! Writing the words for an ability:
//! ```ignore
//! const ASKS: &str = r"(?i)^(?:please\s+)?how(?:'s| is) my battery\s*[?.!]?$";
//! fn battery_words(said: &str) -> Option<serde_json::Value> {
//!     instant::whole(&BATTERY, ASKS, said)
//! }
//! // … instant: Instant::Also(battery_words) on the ability.
//! ```

use std::sync::OnceLock;

use regex::Regex;

use super::{registry, Ability, Instant};
use crate::keepers::kit::roles::Role;

/// The ability the person's words ask for and its input, read with no mind; None when the
/// words are for the mind. `mode`: the chat's mode (an `Also` ability needs it to offer it).
pub fn asked(said: &str, mode: &Role) -> Option<(&'static Ability, serde_json::Value)> {
    let said = said.trim();
    registry::all().find_map(|ability| {
        let reads = match ability.instant {
            Instant::Also(_) if !mode.allows(ability.id) => return None,
            other => other.reads()?,
        };
        reads(said).map(|input| (ability, input))
    })
}

/// A phrasing compiled once (`static CELL: OnceLock<Regex>` beside its pattern).
pub fn pattern(cell: &'static OnceLock<Regex>, source: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(source).expect("an instant phrasing compiles"))
}

/// `{}` when the words are exactly this phrasing (an ability that needs no input).
pub fn whole(cell: &'static OnceLock<Regex>, source: &str, said: &str) -> Option<serde_json::Value> {
    pattern(cell, source).is_match(said.trim()).then(|| serde_json::json!({}))
}

/// An amount of time as people say it, in seconds: `amount` is digits, "a", "an" or "one";
/// `unit` starts with s (seconds), m (minutes) or h (hours). None for anything else.
/// `seconds_in("an", "hour") == Some(3600)`, `seconds_in("10", "mins") == Some(600)`.
pub fn seconds_in(amount: &str, unit: &str) -> Option<i64> {
    let n: i64 = match amount.trim().to_lowercase().as_str() {
        "a" | "an" | "one" => 1,
        digits => digits.parse().ok()?,
    };
    let per = match unit.trim().to_lowercase().chars().next()? {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        _ => return None,
    };
    Some(n * per)
}

/// "7", "7am", "7:30", "7:30 pm", "19:00", "noon" → the time (a bare hour is that hour, 0-23).
pub fn clock(text: &str) -> Option<chrono::NaiveTime> {
    static R: OnceLock<Regex> = OnceLock::new();
    let t = text.trim().to_lowercase().replace('.', "");
    if t == "noon" || t == "midday" {
        return chrono::NaiveTime::from_hms_opt(12, 0, 0);
    }
    let c = pattern(&R, r"^(\d{1,2})(?::(\d{2}))?\s*(am|pm)?$").captures(&t)?;
    let mut hour: u32 = c[1].parse().ok()?;
    let minute: u32 = c.get(2).map_or(Some(0), |m| m.as_str().parse().ok())?;
    match c.get(3).map(|m| m.as_str()) {
        Some(_) if hour == 0 || hour > 12 => return None,
        Some("pm") if hour < 12 => hour += 12,
        Some("am") if hour == 12 => hour = 0,
        _ => {}
    }
    chrono::NaiveTime::from_hms_opt(hour, minute, 0)
}

/// The words with trailing punctuation and spaces taken off ("stretch." → "stretch").
pub fn clean(words: &str) -> String {
    words.trim().trim_end_matches(['.', '!', '?', ',']).trim().to_string()
}

/// Greetings a person may start with before what they ask (longest first, so "good morning" is
/// one greeting).
const GREETINGS: &[&str] = &["good morning", "good afternoon", "good evening", "hello", "hiya", "hey", "okay", "ok", "hi", "yo"];

/// What was asked, without a greeting or the keeper's own name in front of it (FIX-0068):
/// "Hi Nova, remind me in 10 minutes to stretch" → "remind me in 10 minutes to stretch", so
/// speaking to a keeper by name runs the same phrasings as the words alone. A greeting with
/// nothing after it ("Hi Nova!") is the greeting ("Hi"). The name alone is taken off only when
/// a comma or a stop follows it ("Nova, what time is it?"), never from "Nova Scotia's weather".
/// Anything else comes back as said.
pub fn addressed<'a>(said: &'a str, name: &str) -> &'a str {
    let said = without_lead_in(said.trim());
    let gaps: &[char] = &[' ', ',', '!', '.', ':', ';', '-'];
    let greeting = GREETINGS.iter().find_map(|g| leading_word(said, g));
    let after_greeting = greeting.map_or(said, |g| said[g.len()..].trim_start_matches(gaps));
    let mut rest = after_greeting;
    let mut named = false;
    for word in [name.trim(), "there", "keeper"] {
        if word.is_empty() || (word == "there" && greeting.is_none()) {
            continue;
        }
        if let Some(found) = leading_word(after_greeting, word) {
            let tail = &after_greeting[found.len()..];
            if greeting.is_some() || tail.trim_start().starts_with([',', '!', '.', ':', ';']) {
                rest = tail.trim_start_matches(gaps);
                named = true;
            }
            break;
        }
    }
    match (greeting, named, rest.is_empty()) {
        (None, false, _) => said,
        (Some(g), _, true) => g,
        (None, true, true) => said,
        _ => rest,
    }
}

/// Words a person puts before a correction or a thought, that ask nothing themselves:
/// "actually my favourite colour is blue", "oh, and remind me…" (FIX-0069: "actually …" went to
/// the list of what Keeper can do). `(word, needs a comma after it)`: "no, …" is a lead-in, "no
/// thanks" is an answer.
const LEAD_INS: &[(&str, bool)] = &[("actually", false), ("um", false), ("uh", false), ("oh", true), ("well", true), ("no", true), ("sorry", true)];

/// `said` without a lead-in in front of it, when something follows it.
fn without_lead_in(said: &str) -> &str {
    for (word, comma) in LEAD_INS {
        let Some(found) = leading_word(said, word) else { continue };
        let tail = &said[found.len()..];
        if *comma && !tail.starts_with(',') {
            continue;
        }
        let rest = tail.trim_start_matches([' ', ',']);
        if !rest.is_empty() {
            return rest;
        }
    }
    said
}

/// `word` at the start of `text`, any case, as a whole word: the matching slice of `text`.
fn leading_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len())?;
    let whole = text[word.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '\'');
    (head.to_lowercase() == word.to_lowercase() && whole).then_some(head)
}

/// "I love my sister" → "You love your sister": what the person said about themselves, as the
/// keeper says it back (a reminder's text, a fact it learns).
pub fn to_second_person(text: &str) -> String {
    let swapped: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            let lower = w.to_lowercase();
            let core = lower.trim_end_matches([',', '.', '!', '?']);
            let tail = &lower[core.len()..];
            let swapped = match core {
                "i" => "you",
                "i'm" | "im" => "you're",
                "i've" => "you've",
                "i'll" => "you'll",
                "i'd" => "you'd",
                "am" => "are",
                "my" => "your",
                "mine" => "yours",
                "me" => "you",
                "myself" => "yourself",
                _ => return w.to_string(),
            };
            format!("{swapped}{tail}")
        })
        .collect();
    let mut out = swapped.join(" ");
    if let Some(first) = out.get(0..1) {
        out = first.to_uppercase() + &out[1..];
    }
    out
}

#[cfg(test)]
#[path = "instant_tests.rs"]
mod tests;
