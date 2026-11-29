//! The heads-up before an event: a few minutes before each timed event on the person's calendar
//! (Settings, `headsUpMinutes`: off, 5, 10, 15 or 30; `DEFAULT_HEADS_UP` = 10), the keeper says it, like a
//! reminder. Each event is warned once (kept for the day, in memory only); all-day events and
//! events already started are never warned. The calendar is read on this computer only, and only
//! when the person already allowed it: a watch never asks for permission.
//!
//! The same look gives two more heads-ups, each once per event:
//! - time to leave: an event with a place, `Settings::leave_minutes` before it (the person's own
//!   travel time; no map service is asked, so where they go never leaves the Mac);
//! - plug in: an event starts within `BATTERY_LEAD` minutes and the battery is low and not charging.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Local, NaiveDate, Utc};
use tauri::{AppHandle, Manager};

use super::super::super::watch::{Notice, Watch};
use crate::kernel::time;
use crate::pim::Event;
use crate::state::AppState;

/// The leads the person can choose, in minutes (0 = off).
pub const LEADS: [u32; 5] = [0, 5, 10, 15, 30];
/// The travel times the person can choose for "time to leave", in minutes (0 = off).
pub const TRAVEL: [u32; 7] = [0, 10, 15, 20, 30, 45, 60];
/// How soon an event must start for a low battery to be worth a word.
pub const BATTERY_LEAD: u32 = 30;
/// A battery at or below this, not charging, before an event: "plug in now".
pub const LOW_BATTERY: u8 = 20;

/// The watch, listed in `registry::WATCHES`: it looks once a minute.
pub const HEADS_UP: Watch = Watch { id: "calendar-heads-up", every: StdDuration::from_secs(60), tick: |app| Box::pin(look(app)) };

/// The events already warned today (title and start), so a heads-up is said once.
#[derive(Debug, Default)]
pub struct Warned {
    day: Option<NaiveDate>,
    keys: HashSet<String>,
}

static WARNED: LazyLock<Mutex<Warned>> = LazyLock::new(Mutex::default);

/// The heads-ups due at `now` with a lead of `lead` minutes: each timed event that starts within
/// the lead and has not been warned today. A new day forgets yesterday's warnings.
pub fn due(events: &[Event], now: DateTime<Utc>, lead: u32, warned: &mut Warned) -> Vec<Notice> {
    if lead == 0 {
        return Vec::new();
    }
    warned.new_day(now);
    starting_within(events, now, lead).filter_map(|(e, until, key)| warned.keys.insert(key).then(|| Notice::new(line(e, until), "calendar"))).collect()
}

impl Warned {
    /// A new day forgets yesterday's warnings.
    fn new_day(&mut self, now: DateTime<Utc>) {
        let today = now.with_timezone(&Local).date_naive();
        if self.day != Some(today) {
            *self = Warned { day: Some(today), keys: HashSet::new() };
        }
    }
}

/// Timed events starting after `now` and within `minutes`, with how long until each (and a key
/// that is the event's own: its start and title).
fn starting_within(events: &[Event], now: DateTime<Utc>, minutes: u32) -> impl Iterator<Item = (&Event, Duration, String)> {
    events.iter().filter(|e| !e.all_day).filter_map(move |e| {
        let until = time::parse_iso(&e.start)? - now;
        (until > Duration::zero() && until <= Duration::minutes(minutes.into())).then(|| (e, until, format!("{}\u{0}{}", e.start, e.title)))
    })
}

/// "Time to leave for Dentist, at Main Street. It starts in 30 minutes.": each event with a place
/// once, when it starts within `travel` minutes (0 = off).
pub fn leave_due(events: &[Event], now: DateTime<Utc>, travel: u32, warned: &mut Warned) -> Vec<Notice> {
    if travel == 0 {
        return Vec::new();
    }
    warned.new_day(now);
    starting_within(events, now, travel)
        .filter(|(e, _, _)| !e.location.trim().is_empty())
        .filter_map(|(e, until, key)| warned.keys.insert(format!("leave\u{0}{key}")).then(|| Notice::new(format!("Time to leave for {}, at {}. It starts in {}.", e.title.trim().trim_end_matches('.'), e.location.trim(), minutes_words(until)), "calendar")))
        .collect()
}

/// "Your battery is at 14% and Seed swap call starts in 20 minutes. Plug in now.": once per event
/// starting within `BATTERY_LEAD`, when the battery is at or below `LOW_BATTERY` and not on power.
pub fn battery_due(events: &[Event], now: DateTime<Utc>, battery: Option<&crate::platform::Battery>, warned: &mut Warned) -> Vec<Notice> {
    let Some(b) = battery.filter(|b| !b.on_power && b.percent <= LOW_BATTERY) else { return Vec::new() };
    warned.new_day(now);
    // One line for the soonest event; the others are marked so they are not said one by one.
    let mut soon: Vec<_> = starting_within(events, now, BATTERY_LEAD).filter(|(_, _, key)| !warned.keys.contains(&format!("battery\u{0}{key}"))).collect();
    soon.sort_by_key(|(_, until, _)| *until);
    let Some((first, until, _)) = soon.first().cloned() else { return Vec::new() };
    for (_, _, key) in &soon {
        warned.keys.insert(format!("battery\u{0}{key}"));
    }
    vec![Notice::new(format!("Your battery is at {}% and {} starts in {}. Plug in now.", b.percent, first.title.trim().trim_end_matches('.'), minutes_words(until)), "calendar")]
}

/// "1 minute", "20 minutes" (rounded up).
fn minutes_words(until: Duration) -> String {
    let minutes = (until.num_seconds() + 59) / 60;
    if minutes == 1 { "1 minute".into() } else { format!("{minutes} minutes") }
}

/// "In 9 minutes: Dentist, at Main Street." (minutes rounded up, so it never says "in 0 minutes").
pub fn line(e: &Event, until: Duration) -> String {
    let when = format!("In {}", minutes_words(until));
    let title = e.title.trim().trim_end_matches('.');
    match e.location.trim() {
        "" => format!("{when}: {title}."),
        place => format!("{when}: {title}, at {place}."),
    }
}

async fn look(app: &AppHandle) -> Vec<Notice> {
    let settings = app.state::<AppState>().settings();
    let (lead, travel) = (settings.heads_up_minutes, settings.leave_minutes);
    let now = time::now();
    // A minute past the farthest lead, so an event right at the edge is still read.
    let reach = lead.max(travel).max(BATTERY_LEAD);
    let (events, _) = super::read_events(app, now, now + Duration::minutes(i64::from(reach) + 1), false).await;
    if events.is_empty() {
        return Vec::new();
    }
    let battery = crate::platform::battery().await.ok().flatten();
    let Ok(mut warned) = WARNED.lock() else { return Vec::new() };
    let mut notices = leave_due(&events, now, travel, &mut warned);
    notices.extend(due(&events, now, lead, &mut warned));
    notices.extend(battery_due(&events, now, battery.as_ref(), &mut warned));
    notices
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn event(title: &str, start: DateTime<Utc>, all_day: bool) -> Event {
        Event { title: title.into(), start: time::iso(start), end: time::iso(start + Duration::hours(1)), all_day, location: String::new(), calendar: "Home".into() }
    }

    fn noon() -> DateTime<Utc> {
        Local.with_ymd_and_hms(2026, 11, 27, 12, 0, 0).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn an_event_inside_the_lead_is_warned_once() {
        let now = noon();
        let dentist = Event { location: "Main Street".into(), ..event("Dentist", now + Duration::minutes(9), false) };
        let mut warned = Warned::default();
        let first = due(&[dentist.clone()], now, 10, &mut warned);
        assert_eq!(first, vec![Notice::new("In 9 minutes: Dentist, at Main Street.", "calendar")]);
        assert!(due(&[dentist.clone()], now + Duration::minutes(1), 10, &mut warned).is_empty(), "said once");
        // The next day the same title and time is another event.
        let tomorrow = Event { start: time::iso(now + Duration::days(1) + Duration::minutes(9)), ..dentist };
        assert_eq!(due(&[tomorrow], now + Duration::days(1), 10, &mut warned).len(), 1);
    }

    #[test]
    fn all_day_past_far_and_off_are_not_warned() {
        let now = noon();
        let mut warned = Warned::default();
        let events = [event("Holiday", now + Duration::minutes(5), true), event("Standup", now - Duration::minutes(1), false), event("Lunch", now + Duration::minutes(11), false), event("Now", now, false)];
        assert!(due(&events, now, 10, &mut warned).is_empty(), "all-day, started, beyond the lead, starting this second");
        assert!(due(&[event("Call", now + Duration::minutes(3), false)], now, 0, &mut warned).is_empty(), "off");
        assert_eq!(due(&[event("Lunch", now + Duration::minutes(11), false)], now, 15, &mut warned).len(), 1, "a longer lead reaches it");
    }

    #[test]
    fn time_to_leave_is_said_once_for_events_with_a_place() {
        let now = noon();
        let mut warned = Warned::default();
        let dentist = Event { location: "Main Street".into(), ..event("Dentist", now + Duration::minutes(29), false) };
        let call = event("Call", now + Duration::minutes(20), false);
        assert_eq!(leave_due(&[dentist.clone(), call.clone()], now, 30, &mut warned), vec![Notice::new("Time to leave for Dentist, at Main Street. It starts in 29 minutes.", "calendar")]);
        assert!(leave_due(&[dentist.clone()], now + Duration::minutes(1), 30, &mut warned).is_empty(), "once");
        assert_eq!(due(&[dentist.clone()], now + Duration::minutes(20), 10, &mut warned).len(), 1, "the heads-up is its own line");
        assert!(leave_due(&[dentist], now, 0, &mut Warned::default()).is_empty(), "off");
    }

    #[test]
    fn a_low_battery_before_an_event_says_plug_in_once() {
        let now = noon();
        let low = crate::platform::Battery { percent: 14, state: "on battery".into(), on_power: false, remaining: None };
        let events = [event("Seed swap call", now + Duration::minutes(20), false), event("Later", now + Duration::minutes(25), false)];
        let mut warned = Warned::default();
        assert_eq!(battery_due(&events, now, Some(&low), &mut warned), vec![Notice::new("Your battery is at 14% and Seed swap call starts in 20 minutes. Plug in now.", "calendar")]);
        assert!(battery_due(&events, now + Duration::minutes(1), Some(&low), &mut warned).is_empty(), "one line for both, once");
        let charging = crate::platform::Battery { on_power: true, ..low.clone() };
        let fine = crate::platform::Battery { percent: 60, ..low.clone() };
        assert!(battery_due(&events, now, Some(&charging), &mut Warned::default()).is_empty());
        assert!(battery_due(&events, now, Some(&fine), &mut Warned::default()).is_empty());
        assert!(battery_due(&events, now, None, &mut Warned::default()).is_empty(), "a desktop Mac has no battery");
        assert!(battery_due(&[event("Far", now + Duration::minutes(45), false)], now, Some(&low), &mut Warned::default()).is_empty());
    }

    #[test]
    fn the_line_rounds_up_and_names_the_place() {
        let e = event("Call Maya.", noon(), false);
        assert_eq!(line(&e, Duration::seconds(30)), "In 1 minute: Call Maya.");
        assert_eq!(line(&e, Duration::seconds(600)), "In 10 minutes: Call Maya.");
        assert!(LEADS.contains(&crate::kernel::settings::DEFAULT_HEADS_UP));
    }
}
