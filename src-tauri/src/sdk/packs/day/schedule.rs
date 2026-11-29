//! The briefs at a set time: the morning brief at `Settings::brief_at` and the evening brief at
//! `Settings::evening_at` (both "HH:MM" local, "" = off), each said once a day by itself. The
//! watch only decides WHEN; the window runs the brief as an ordinary turn (`brief_now`), so it
//! is shown, spoken and remembered like one the person asked for.
//!
//! A brief whose time passed while the Mac slept is still said on waking, within `GRACE`; later
//! than that it is skipped for the day (a 7:30 brief at 2 pm is noise). A morning brief already
//! shown on opening Keeper today is not said again.

use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Local, NaiveTime};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use super::super::super::watch::{Notice, Watch};
use crate::kernel::events;
use crate::state::AppState;

/// How late a brief may still be said after its time (the Mac was asleep or Keeper closed).
pub const GRACE: Duration = Duration::hours(2);

/// The watch, listed in `registry::WATCHES`. It says nothing itself (no notices): it asks the
/// window for the brief.
pub const BRIEFS: Watch = Watch { id: "scheduled-briefs", every: StdDuration::from_secs(30), tick: |app| Box::pin(look(app)) };

/// "07:30" or "7:30" → the time; anything else (including "") → None.
pub fn clock_time(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text.trim(), "%H:%M").ok()
}

/// Whether the brief set for `at` is due at `now`: its time today has passed, by no more than
/// `GRACE`, and it was not already given today (`last` is the day it last was, "YYYY-MM-DD").
pub fn due(at: &str, last: &str, now: DateTime<Local>) -> bool {
    let Some(time) = clock_time(at) else { return false };
    let today = now.date_naive();
    if last == today.format("%Y-%m-%d").to_string() {
        return false;
    }
    let Some(set) = today.and_time(time).and_local_timezone(Local).earliest() else { return false };
    now >= set && now - set <= GRACE
}

async fn look(app: &AppHandle) -> Vec<Notice> {
    let state = app.state::<AppState>();
    let s = state.settings();
    let now = Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    let kind = if due(&s.brief_at, &s.last_brief, now) {
        let _ = state.update_settings(|s| s.last_brief = today);
        "morning"
    } else if due(&s.evening_at, &s.last_evening_brief, now) {
        let _ = state.update_settings(|s| s.last_evening_brief = today);
        "evening"
    } else {
        return Vec::new();
    };
    eprintln!("[watch] the {kind} brief is due");
    let _ = app.emit(events::BRIEF_DUE, json!({ "kind": kind }));
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 11, 28, h, m, 0).unwrap()
    }

    #[test]
    fn a_brief_is_due_once_from_its_time_until_the_grace_runs_out() {
        assert!(!due("07:30", "", at(7, 29)), "not yet");
        assert!(due("07:30", "", at(7, 30)));
        assert!(due("7:30", "2026-11-27", at(9, 0)), "the Mac woke at 9: still said");
        assert!(!due("07:30", "", at(9, 31)), "too late: skipped today");
        assert!(!due("07:30", "2026-11-28", at(7, 45)), "already given today");
        assert!(!due("", "", at(7, 30)), "off");
        assert!(!due("7.30am", "", at(7, 30)), "not a time");
        assert!(clock_time("21:00").is_some() && clock_time("25:00").is_none());
    }
}
