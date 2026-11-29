//! The person's own records on this computer: their calendar and contacts (through `pim`, read
//! and written here and never sent anywhere).

use super::super::{input, Ability, Access, Cx, Done, Instant, ALL};
use chrono::{DateTime, Duration, FixedOffset, Local, NaiveDateTime, TimeZone};

use crate::kernel::{DeskError, Result};

/// How long an event lasts when only its start is given.
const DEFAULT_MINUTES: i64 = 60;

pub const ABILITIES: &[Ability] = &[
    Ability {
        id: "add-event",
        how: "{\"title\": \"Dentist\", \"start\": \"2026-12-01T15:00:00-05:00\", \"end\": \"2026-12-01T16:00:00-05:00\"} puts an event on the person's calendar (RFC 3339 times with offset; a start without an offset is the Mac's local time; \"minutes\" in place of \"end\", else an hour)",
        access: Access::Personal,
        platforms: ALL, modes: &["assistant", "companion"], instant: Instant::Also(super::event_words::event_words),
        run: |input, cx| Box::pin(add_event(input, cx)),
    },
    Ability {
        id: "find-contact",
        how: "{\"name\": \"Hannah\"} looks someone up in the person's contacts (phone numbers, emails)",
        access: Access::Personal,
        platforms: ALL, modes: &["assistant", "companion"], instant: Instant::No,
        run: |input, cx| Box::pin(find_contact(input, cx)),
    },
];

/// The calendar validates the span (RFC 3339, end after start, at most a year).
async fn add_event(input: &serde_json::Value, cx: &Cx<'_>) -> Result<Done> {
    let (start, end) = event_times(input, &Local)?;
    ask_if_never_asked(cx, Book::Calendar).await;
    let event = crate::pim::create_event(cx.app, input::text(input, "title")?, &start, &end).await?;
    Ok(Done::said(added_words(&event.title, &event.calendar)))
}

/// The start and end as RFC 3339. A start written without an offset ("2026-12-05T10:00:00", as a
/// mind often writes it) is a time in `zone`; a missing end is the start plus "minutes" (an hour
/// when that is missing too), so "an hour at 10" never fails for want of an end.
fn event_times<Z: TimeZone>(input: &serde_json::Value, zone: &Z) -> Result<(String, String)> {
    let start = moment(input::text(input, "start")?, zone)?;
    let end = match input::optional(input, "end") {
        Some(end) => moment(end, zone)?,
        None => start + Duration::minutes(input::number(input, "minutes", 1, 24 * 60).unwrap_or(DEFAULT_MINUTES)),
    };
    Ok((start.to_rfc3339(), end.to_rfc3339()))
}

fn moment<Z: TimeZone>(said: &str, zone: &Z) -> Result<DateTime<FixedOffset>> {
    if let Ok(at) = DateTime::parse_from_rfc3339(said) {
        return Ok(at);
    }
    NaiveDateTime::parse_from_str(said, "%Y-%m-%dT%H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(said, "%Y-%m-%dT%H:%M"))
        .ok()
        .and_then(|naive| zone.from_local_datetime(&naive).earliest())
        .map(|at| at.fixed_offset())
        .ok_or_else(|| DeskError::Invalid("That time isn't a date I can read.".into()))
}

/// Which of the person's records an ability reaches.
#[derive(Clone, Copy)]
enum Book {
    Calendar,
    Contacts,
}

/// The person asked for this, so a permission macOS has never asked for is asked now (as reading
/// the calendar does): without it, a fresh install answered "isn't allowed" with no question
/// ever shown (the VM sweep, FIX-0064). Whatever they answer, the helper's own check decides.
async fn ask_if_never_asked(cx: &Cx<'_>, book: Book) {
    let (calendar, contacts) = crate::pim::access(cx.app).await;
    let access = match book {
        Book::Calendar => calendar,
        Book::Contacts => contacts,
    };
    if access == crate::pim::Access::NotAsked {
        crate::pim::request_access(cx.app).await;
    }
}

/// "Added "Dentist" to your Work calendar."; a calendar called just "Calendar" (the default)
/// is "your calendar", never "your Calendar calendar".
fn added_words(title: &str, calendar: &str) -> String {
    let named = calendar.trim();
    if named.is_empty() || named.eq_ignore_ascii_case("calendar") {
        format!("Added \"{title}\" to your calendar.")
    } else {
        format!("Added \"{title}\" to your {named} calendar.")
    }
}

async fn find_contact(input: &serde_json::Value, cx: &Cx<'_>) -> Result<Done> {
    let name = input::optional(input, "name").unwrap_or_default();
    ask_if_never_asked(cx, Book::Contacts).await;
    let found = crate::pim::find_contacts(cx.app, name, 3).await?;
    if found.is_empty() {
        return Ok(Done::answer(format!("I couldn't find {name} in your contacts.")));
    }
    Ok(Done::answer(found.iter().map(|c| format!("{}: {}", c.name, c.phones.iter().chain(&c.emails).cloned().collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join("; ")))
}

#[cfg(test)]
mod tests {
    // FIX-0049: "Added "Dentist appointment" to your Calendar calendar."
    #[test]
    fn the_default_calendar_is_just_your_calendar() {
        assert_eq!(super::added_words("Dentist", "Calendar"), "Added \"Dentist\" to your calendar.");
        assert_eq!(super::added_words("Dentist", "Work"), "Added \"Dentist\" to your Work calendar.");
    }

    // The sweep's "That needs a end." for a start without an end.
    #[test]
    fn an_event_without_an_end_lasts_its_minutes_or_an_hour() {
        let zone = chrono::FixedOffset::west_opt(5 * 3600).unwrap();
        let times = |v: serde_json::Value| super::event_times(&v, &zone).unwrap();
        assert_eq!(times(serde_json::json!({ "start": "2026-12-05T10:00:00" })), ("2026-12-05T10:00:00-05:00".into(), "2026-12-05T11:00:00-05:00".into()));
        assert_eq!(times(serde_json::json!({ "start": "2026-12-05T10:00", "minutes": 30 })).1, "2026-12-05T10:30:00-05:00");
        assert_eq!(times(serde_json::json!({ "start": "2026-12-05T10:00:00Z", "end": "2026-12-05T12:00:00Z" })).1, "2026-12-05T12:00:00+00:00");
        assert!(super::event_times(&serde_json::json!({ "start": "Saturday" }), &zone).is_err());
    }
}
