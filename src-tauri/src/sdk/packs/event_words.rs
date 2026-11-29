//! The whole phrasings that put an event on the calendar with no mind (`add-event`'s
//! `Instant::Also`):
//!
//! - "add the seed swap to my calendar tomorrow at 10am", "put Dentist on my calendar on Friday at 3:30 pm"
//! - "schedule a call with Maya tomorrow at 9am for 30 minutes"
//!
//! Conservative, like reminders: the time needs am/pm or hours:minutes ("at 5" could be either),
//! the day is today, tomorrow or a weekday name (anything else, a date, a repeat, goes to the
//! mind), and a time already past today is the mind's to ask about.

use std::sync::OnceLock;

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, Weekday};
use regex::Regex;
use serde_json::{json, Value};

use super::super::instant;

const DAY: &str = r"(today|tonight|tomorrow|(?:on\s+|this\s+|next\s+)?(?:mon|tues|wednes|thurs|fri|satur|sun)day)";
const TIME: &str = r"(\d{1,2}:\d{2}\s*(?:a\.?m\.?|p\.?m\.?)?|\d{1,2}\s*(?:a\.?m\.?|p\.?m\.?)|noon)";
const LENGTH: &str = r"(?:\s+for\s+(an?|half an|\d{1,3})\s*(hours?|hrs?|minutes?|mins?))?";

/// The `add-event` input: `{"title", "start": "YYYY-MM-DDTHH:MM" (local), "minutes"?}`.
pub fn event_words(said: &str) -> Option<Value> {
    let now = Local::now().naive_local();
    event_words_at(said, now)
}

/// [`event_words`] as at `now` (local), for tests.
pub fn event_words_at(said: &str, now: NaiveDateTime) -> Option<Value> {
    static CAL: OnceLock<Regex> = OnceLock::new();
    static SCHEDULE: OnceLock<Regex> = OnceLock::new();
    let calendar = format!(r"(?i)^(?:please\s+)?(?:add|put)\s+(.{{2,80}}?)\s+(?:to|on|in)\s+(?:my|the)\s+calendar\s+{DAY}?\s*at\s+{TIME}{LENGTH}\s*[.!]?$");
    // "schedule" names the calendar by itself; "add" and "put" need the word ("add milk to my
    // shopping list tomorrow at 10am" is not an event).
    let schedule = format!(r"(?i)^(?:please\s+)?(?:schedule\s+(.{{2,80}}?)\s+{DAY}\s+at\s+{TIME}{LENGTH}(?:\s+(?:to|on|in)\s+(?:my|the)\s+calendar)?|(?:add|put)\s+(.{{2,80}}?)\s+{DAY}\s+at\s+{TIME}{LENGTH}\s+(?:to|on|in)\s+(?:my|the)\s+calendar)\s*[.!]?$");
    // Either phrasing gives the same five parts: title, day, time, then the length's amount and unit.
    let parts: [Option<String>; 5] = if let Some(c) = instant::pattern(&CAL, &calendar).captures(said.trim()) {
        std::array::from_fn(|i| c.get(i + 1).map(|m| m.as_str().to_string()))
    } else {
        let c = instant::pattern(&SCHEDULE, &schedule).captures(said.trim())?;
        let offset = if c.get(1).is_some() { 1 } else { 6 };
        std::array::from_fn(|i| c.get(i + offset).map(|m| m.as_str().to_string()))
    };
    let title = title(parts[0].as_deref()?)?;
    let day = day(parts[1].as_deref(), now.date())?;
    let start = day.and_time(instant::clock(parts[2].as_deref()?)?);
    if start <= now {
        return None;
    }
    let mut out = json!({ "title": title, "start": start.format("%Y-%m-%dT%H:%M").to_string() });
    if let (Some(amount), Some(unit)) = (&parts[3], &parts[4]) {
        let minutes = match amount.to_lowercase().as_str() {
            "half an" => 30,
            a => instant::seconds_in(a, unit)? / 60,
        };
        out["minutes"] = json!(minutes);
    }
    Some(out)
}

/// "the seed swap" → "Seed swap"; None for words that are not an event's name.
fn title(raw: &str) -> Option<String> {
    let words = instant::clean(raw);
    let words = ["the ", "a ", "an ", "my "].iter().find_map(|a| words.strip_prefix(a).or_else(|| words.strip_prefix(&a.to_uppercase()[..1]).and_then(|w| w.strip_prefix(&a[1..])))).unwrap_or(&words).trim().to_string();
    let lower = words.to_lowercase();
    if words.chars().count() < 2 || lower.starts_with("reminder") || lower.starts_with("remind") || lower == "it" || lower == "that" {
        return None;
    }
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
}

/// The day the words name, from `today` ("Friday" is the next Friday, or today when it is one;
/// "next Friday" is the one after that).
fn day(words: Option<&str>, today: NaiveDate) -> Option<NaiveDate> {
    let words = words.unwrap_or("today").to_lowercase();
    match words.as_str() {
        "today" | "tonight" => return Some(today),
        "tomorrow" => return today.succ_opt(),
        _ => {}
    }
    let next = words.starts_with("next ");
    let name = words.trim_start_matches("on ").trim_start_matches("this ").trim_start_matches("next ");
    let weekday: Weekday = name.parse().ok()?;
    let ahead = (7 + weekday.num_days_from_monday() as i64 - today.weekday().num_days_from_monday() as i64) % 7;
    Some(today + Duration::days(if next && ahead == 0 { 7 } else if next { ahead + 7 } else { ahead }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saturday_9am() -> NaiveDateTime {
        // 2026-11-28 is a Saturday.
        NaiveDate::from_ymd_opt(2026, 11, 28).unwrap().and_hms_opt(9, 0, 0).unwrap()
    }

    #[test]
    fn an_event_with_its_day_and_time() {
        let at = |said: &str| event_words_at(said, saturday_9am());
        assert_eq!(at("add the seed swap to my calendar tomorrow at 10am"), Some(json!({ "title": "Seed swap", "start": "2026-11-29T10:00" })));
        assert_eq!(at("Put Dentist on my calendar on Friday at 3:30 pm."), Some(json!({ "title": "Dentist", "start": "2026-12-04T15:30" })));
        assert_eq!(at("schedule a call with Maya tomorrow at 9am for 30 minutes"), Some(json!({ "title": "Call with Maya", "start": "2026-11-29T09:00", "minutes": 30 })));
        assert_eq!(at("add lunch to the calendar at 12:30 for an hour"), Some(json!({ "title": "Lunch", "start": "2026-11-28T12:30", "minutes": 60 })));
        assert_eq!(at("schedule the garden club next saturday at 2pm"), Some(json!({ "title": "Garden club", "start": "2026-12-05T14:00" })));
        assert_eq!(at("add yoga tomorrow at 7am to my calendar"), Some(json!({ "title": "Yoga", "start": "2026-11-29T07:00" })));
    }

    #[test]
    fn unclear_or_past_times_go_to_the_mind() {
        let at = |said: &str| event_words_at(said, saturday_9am());
        for mind in ["add the seed swap to my calendar tomorrow at 5", "add lunch to my calendar at 8am", "add dinner to my calendar on 12 December at 7pm", "schedule a meeting", "add it to my calendar tomorrow at 10am", "add milk to my shopping list tomorrow at 10am"] {
            assert_eq!(at(mind), None, "{mind}");
        }
    }
}
