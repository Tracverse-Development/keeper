//! The person's time: "what's on today / tomorrow / next week" (`upcoming`: calendar events and reminders in
//! one agenda), and the heads-up before each event (`heads_up`, a watch). Events are read on this
//! computer through `pim` and never sent anywhere. (Adding an event is `add-event`, in `personal`.)

pub mod heads_up;

use std::sync::OnceLock;

use regex::Regex;

use super::super::{agenda, input, instant, Ability, Access, Cx, Done, Instant, ALL};
use crate::kernel::{time, DeskError, Result};
use crate::pim::{Access as PimAccess, Event};

pub const ABILITIES: &[Ability] = &[Ability {
    id: "upcoming",
    how: "{\"day\": \"tomorrow\"} shows what's on that day (\"today\", \"tomorrow\", \"this week\" or \"next week\"): calendar events and reminders together, in time order, as an agenda",
    access: Access::Personal,
    platforms: ALL, modes: &["assistant", "companion"], instant: Instant::Also(tomorrow_words),
    run: |input, cx| Box::pin(upcoming(input, cx)),
}];

/// "What's on tomorrow?", "what do I have next week?", "what's my week look like" (whole
/// phrasings; "what's on today" is the morning brief, "how was my week" the week's review).
const AHEAD_ASKS: &str = r"(?i)^(?:please\s+)?(?:what(?:'s| is) on (?:for )?|what do i have (?:on |going on )?|what(?:'s| is) happening |what(?:'s| is) (?:my day|my schedule) )(tomorrow|this week|next week)\s*[?.!]?$|^(?:please\s+)?what(?:'s| is| does) my (week|next week) look(?:ing)? like\s*[?.!]?$";

/// "What's on my calendar this week?", "what's in my diary tomorrow", "what's coming up?",
/// "anything coming up next week" (FIX-0069: these went to the list of what Keeper can do). With
/// no day named, this week.
const CALENDAR_ASKS: &str = r"(?i)^(?:please\s+)?(?:what(?:'s| is) (?:on|in) my (?:calendar|diary|schedule|agenda)|(?:show|check)(?: me)? my (?:calendar|diary|schedule|agenda)|what(?:'s| is) coming up|(?:is there )?anything coming up|what have i got coming up)(?:\s+(?:for\s+)?(tomorrow|this week|next week))?\s*[?.!]?$";

fn tomorrow_words(said: &str) -> Option<serde_json::Value> {
    static R: OnceLock<Regex> = OnceLock::new();
    static CAL: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = instant::pattern(&CAL, CALENDAR_ASKS).captures(said.trim()) {
        return Some(serde_json::json!({ "day": c.get(1).map_or("this week".to_string(), |d| d.as_str().to_lowercase()) }));
    }
    let c = instant::pattern(&R, AHEAD_ASKS).captures(said.trim())?;
    let when = c.get(1).or_else(|| c.get(2))?.as_str().to_lowercase();
    Some(serde_json::json!({ "day": if when == "week" { "this week".to_string() } else { when } }))
}

/// The calendar's events between two instants, read only with the person's permission, and the
/// words to say when it could not be read (None when there is nothing to say). `ask`: the person
/// asked for this, so a permission never asked may be asked now (never from a watch).
pub async fn read_events(app: &tauri::AppHandle, from: chrono::DateTime<chrono::Utc>, to: chrono::DateTime<chrono::Utc>, ask: bool) -> (Vec<Event>, Option<&'static str>) {
    let (mut calendar, _) = crate::pim::access(app).await;
    if ask && calendar == PimAccess::NotAsked {
        calendar = crate::pim::request_access(app).await.0;
        // The question went unanswered (the helper's wait ends as "unsupported"): it was not read,
        // so never "nothing on your calendar" (FIX-0050).
        if !matches!(calendar, PimAccess::Allowed | PimAccess::Denied) {
            return (Vec::new(), Some(UNANSWERED));
        }
    }
    match calendar {
        PimAccess::Allowed => match crate::pim::events(app, &time::iso(from), &time::iso(to)).await {
            Ok(events) => (events, None),
            Err(_) => (Vec::new(), Some("I couldn't read your calendar just now.")),
        },
        PimAccess::Denied => (Vec::new(), Some("I can't see your calendar: allow Keeper in System Settings, Privacy & Security, Calendars.")),
        PimAccess::NotAsked | PimAccess::Unsupported => (Vec::new(), None),
    }
}

/// Said when the calendar question macOS showed was not answered in time.
const UNANSWERED: &str = "I need your permission to read your calendar: answer the question macOS is showing, then ask me again.";

fn counted(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// The sentence for a day's agenda: "Tomorrow you have 2 events and 1 reminder. First: Dentist at 9:00 AM."
pub fn day_words(day: agenda::Day, events: usize, reminders: usize, first: Option<(&str, &str)>) -> String {
    let what = match (events, reminders) {
        (0, 0) => return format!("Nothing on your calendar or reminders {}.", day.word()),
        (e, 0) => counted(e, "event"),
        (0, r) => counted(r, "reminder"),
        (e, r) => format!("{} and {}", counted(e, "event"), counted(r, "reminder")),
    };
    let lead = match day {
        agenda::Day::Today => "Still ahead today",
        agenda::Day::Tomorrow => "Tomorrow",
        agenda::Day::ThisWeek => "Still ahead this week",
        agenda::Day::NextWeek => "Next week",
    };
    match first {
        Some((title, at)) => format!("{lead} you have {what}. First: {title}, {at}."),
        None => format!("{lead} you have {what}."),
    }
}

async fn upcoming(input: &serde_json::Value, cx: &Cx<'_>) -> Result<Done> {
    let day = agenda::Day::from_words(input::optional(input, "day").unwrap_or("today")).ok_or_else(|| DeskError::Invalid("I can show today, tomorrow, this week or next week.".into()))?;
    let now = time::now();
    let (from, to) = day.span(now);
    let (events, note) = read_events(cx.app, from, to, true).await;
    let reminders: Vec<_> = super::reminders::upcoming(cx).await.into_iter().filter(|r| time::parse_iso(&r.due_at).is_some_and(|d| d >= from && d < to)).collect();
    // A day's rows are labelled from its own start, so each shows just its clock; a week's from
    // now, so each names its day ("Mon 9:00 AM").
    let rows = agenda::rows(&events, &reminders, if day.is_week() { now } else { from });
    let first = agenda::first(&events, &reminders, now);
    let mut summary = day_words(day, events.len(), reminders.len(), first.as_ref().map(|(t, a)| (t.as_str(), a.as_str())));
    if let Some(note) = note {
        summary = format!("{summary} {note}");
    }
    let done = Done::answer(summary);
    Ok(if rows.is_empty() { done } else { done.showing(agenda::panel(&format!("agenda-{}", day.word()), &day.title(now), rows)) })
}

#[cfg(test)]
mod tests {
    use super::agenda::Day;

    #[test]
    fn tomorrow_phrasings_ask_for_tomorrow() {
        assert_eq!(super::tomorrow_words("What's on tomorrow?").unwrap()["day"], "tomorrow");
        assert_eq!(super::tomorrow_words("what do I have tomorrow").unwrap()["day"], "tomorrow");
        assert_eq!(super::tomorrow_words("what's on tomorrow's news"), None);
        // The sweep: "what's on next week" went to the mind.
        assert_eq!(super::tomorrow_words("what's on next week").unwrap()["day"], "next week");
        assert_eq!(super::tomorrow_words("What do I have this week?").unwrap()["day"], "this week");
        assert_eq!(super::tomorrow_words("what does my week look like").unwrap()["day"], "this week");
        assert_eq!(super::tomorrow_words("how was my week"), None, "the week's review");
        // FIX-0069: the calendar asked for by name, and "what's coming up".
        for (said, day) in [("what's on my calendar this week?", "this week"), ("What's on my calendar?", "this week"), ("what's in my diary tomorrow", "tomorrow"), ("what's coming up?", "this week"), ("anything coming up next week", "next week"), ("show me my calendar", "this week")] {
            assert_eq!(super::tomorrow_words(said).unwrap()["day"], day, "{said}");
        }
        assert_eq!(super::tomorrow_words("what's coming up in the news"), None);
    }

    #[test]
    fn a_days_agenda_in_one_sentence() {
        assert_eq!(super::day_words(Day::Tomorrow, 0, 0, None), "Nothing on your calendar or reminders tomorrow.");
        assert_eq!(super::day_words(Day::Tomorrow, 2, 1, Some(("Dentist", "tomorrow at 9:00 AM"))), "Tomorrow you have 2 events and 1 reminder. First: Dentist, tomorrow at 9:00 AM.");
        assert_eq!(super::day_words(Day::Today, 0, 3, Some(("call Maya", "today at 5:30 PM"))), "Still ahead today you have 3 reminders. First: call Maya, today at 5:30 PM.");
    }
}
