//! The reminder clock. A reminder is written to the DKG first (so it survives a restart:
//! `Memory::upcoming_reminders` reloads them at launch), then scheduled here. When one comes
//! due the scheduler calls `on_due` (the app speaks it and shows a notification).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Local, NaiveTime, TimeZone, Utc};

use crate::kernel::time;
use crate::memory::Reminder;

/// The longest a reminder may wait (a week); longer asks are refused, not silently clipped.
const LONGEST: i64 = 7 * 24 * 3600;

/// When an `inSeconds` / `atLocal` input comes due, relative to `now`.
pub fn due_time(input: &serde_json::Value, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    if let Some(secs) = input["inSeconds"].as_i64() {
        return (1..=LONGEST).contains(&secs).then(|| now + Duration::seconds(secs));
    }
    let at = input["atLocal"].as_str()?;
    let t = NaiveTime::parse_from_str(at, "%H:%M").ok()?;
    let local_now = now.with_timezone(&Local);
    let day = match input["onDay"].as_str() {
        None => None,
        Some(named) => Some(day_named(named, local_now.date_naive())?),
    };
    let mut due = Local.from_local_datetime(&day.unwrap_or(local_now.date_naive()).and_time(t)).earliest()?;
    if due <= local_now {
        match input["onDay"].as_str().map(str::to_lowercase).as_deref() {
            // A time already gone today or tomorrow is refused, never moved to another day.
            Some("today") | Some("tomorrow") => return None,
            // The same weekday as today, at a time gone: next week.
            Some(_) => due += Duration::days(7),
            None => due += Duration::days(1),
        }
    }
    (due - local_now <= Duration::seconds(LONGEST)).then(|| due.with_timezone(&Utc))
}

/// The date of a day named in a reminder, from `today`: "today", "tomorrow" or a weekday (the
/// next one, today included). None for anything else.
fn day_named(named: &str, today: chrono::NaiveDate) -> Option<chrono::NaiveDate> {
    use chrono::Datelike;
    let named = named.trim().to_lowercase();
    match named.as_str() {
        "today" => return Some(today),
        "tomorrow" => return today.succ_opt(),
        _ => {}
    }
    let weekday: chrono::Weekday = named.parse().ok()?;
    let ahead = (7 + weekday.num_days_from_monday() - today.weekday().num_days_from_monday()) % 7;
    Some(today + Duration::days(i64::from(ahead)))
}

/// The ways a reminder can repeat.
pub const REPEATS: [&str; 3] = ["daily", "weekdays", "weekly"];

/// The repeat an input asks for: "" (once) or one of `REPEATS`; anything else is refused in words.
pub fn repeat_of(input: &serde_json::Value) -> Result<String, String> {
    match input["repeat"].as_str().map(|r| r.trim().to_lowercase()) {
        None => Ok(String::new()),
        Some(r) if r.is_empty() || r == "once" || r == "none" => Ok(String::new()),
        Some(r) if REPEATS.contains(&r.as_str()) => Ok(r),
        Some(_) => Err("A reminder can repeat daily, on weekdays or weekly.".into()),
    }
}

/// When a repeating reminder due at `due` comes round again: the same clock time on the next
/// day, the next weekday, or a week on, in the person's own time (so it stays at 9:00 across a
/// clock change). None for a reminder that does not repeat.
pub fn next_due(due: DateTime<Utc>, repeat: &str) -> Option<DateTime<Utc>> {
    use chrono::Datelike;
    let local = due.with_timezone(&Local);
    let mut day = local.date_naive();
    match repeat {
        "daily" => day += Duration::days(1),
        "weekly" => day += Duration::days(7),
        "weekdays" => loop {
            day += Duration::days(1);
            if day.weekday().number_from_monday() <= 5 {
                break;
            }
        },
        _ => return None,
    }
    Local.from_local_datetime(&day.and_time(local.time())).earliest().map(|t| t.with_timezone(&Utc))
}

/// "every day", "on weekdays", "every week" (or nothing, for a reminder that happens once).
pub fn repeat_words(repeat: &str) -> &'static str {
    match repeat {
        "daily" => " every day",
        "weekdays" => " every weekday",
        "weekly" => " every week",
        _ => "",
    }
}

type OnDue = Arc<dyn Fn(Reminder) + Send + Sync>;

pub use super::marks::Cancelled;
use super::marks::{marked, Marks};

#[derive(Clone)]
pub struct Scheduler {
    on_due: OnDue,
    /// Every reminder scheduled this session, by `slot` (its keeper and id: two keepers can hold
    /// the same words at the same time, and a reminder's id is made from those).
    scheduled: Arc<Mutex<HashSet<String>>>,
    /// Reminders that come due before this moment wait for it (a focus session is running).
    held_until: Arc<Mutex<Option<DateTime<Utc>>>>,
    /// Reminders the person deleted (they never fire) and those that fired (`Marks`).
    marks: Arc<Mutex<Marks>>,
    /// The reminder that fired last (what "snooze" means).
    last: Arc<Mutex<Option<Reminder>>>,
    /// The reminder set or moved last, and when (with `last`, what "it" means: `recent::resolve`).
    set_last: Arc<Mutex<Option<(Reminder, DateTime<Utc>)>>>,
}

/// A scheduled reminder's key: its keeper, then its id (a cancel by id alone still stops it).
pub(super) fn slot(keeper: &str, id: &str) -> String {
    format!("{keeper}\u{0}{id}")
}

/// How often a held reminder looks whether the hold was lifted early.
const HOLD_CHECK: std::time::Duration = std::time::Duration::from_secs(5);

/// How long a reminder due now still has to wait under a hold (None: deliver it).
fn held_for(held_until: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Option<std::time::Duration> {
    held_until.filter(|until| *until > now).map(|until| (until - now).to_std().unwrap_or_default().min(HOLD_CHECK))
}

/// Is `at` the time `reminder` is already due? A reminder's id is made from its words and its
/// due time, so a reminder "moved" to its own time is the same reminder: moving it would take it
/// off the clock and set it again under the same id, which the clock then refuses (G33.2).
pub fn already_due_at(reminder: &Reminder, at: DateTime<Utc>) -> bool {
    time::parse_iso(&reminder.due_at) == Some(at)
}

impl Scheduler {
    pub fn new(on_due: impl Fn(Reminder) + Send + Sync + 'static) -> Scheduler {
        Scheduler { on_due: Arc::new(on_due), scheduled: Arc::new(Mutex::new(HashSet::new())), held_until: Arc::new(Mutex::new(None)), marks: Arc::new(Mutex::new(Marks::default())), last: Arc::new(Mutex::new(None)), set_last: Arc::new(Mutex::new(None)) }
    }

    /// Hold reminders until `until` (a focus session), or lift the hold with None: anything
    /// that came due meanwhile is delivered within a few seconds. Never longer than asked.
    pub fn hold(&self, until: Option<DateTime<Utc>>) {
        if let Ok(mut held) = self.held_until.lock() {
            *held = until;
        }
    }

    /// Is a focus session holding reminders at `now`? (Watches do not look meanwhile.)
    pub fn holding(&self, now: DateTime<Utc>) -> bool {
        held_for(self.held_until.lock().ok().and_then(|h| *h), now).is_some()
    }

    /// Schedule once; scheduling the same reminder again (a reload) is a no-op.
    pub fn schedule(&self, reminder: Reminder) {
        let Some(due) = time::parse_iso(&reminder.due_at) else { return };
        if !self.scheduled.lock().map(|mut s| s.insert(slot(&reminder.keeper, &reminder.id))).unwrap_or(false) {
            return;
        }
        let (on_due, held_until, marks, last) = (self.on_due.clone(), self.held_until.clone(), self.marks.clone(), self.last.clone());
        tauri::async_runtime::spawn(async move {
            time::sleep_until(due).await;
            while let Some(more) = held_for(held_until.lock().ok().and_then(|h| *h), time::now()) {
                tokio::time::sleep(more).await;
            }
            // Decided under the lock a cancel takes: a cancel either came first or learns it was late.
            if !marked(&marks, |m| m.claim(&reminder.keeper, &reminder.id)) {
                return;
            }
            if let Ok(mut l) = last.lock() {
                *l = Some(reminder.clone());
            }
            on_due(reminder);
        });
    }

    /// A reminder the person deleted will not fire, nor come round again if it repeats. Says
    /// whether it had already gone off, so the person is never told "I won't remind you" after it did.
    pub fn cancel(&self, id: &str) -> Cancelled {
        marked(&self.marks, |m| m.cancel(id))
    }

    /// A reminder moved to another time does not fire at this one; says whether it already went
    /// (then it stays as history, and a repeating one still comes round as usual).
    pub fn skip(&self, id: &str) -> Cancelled {
        marked(&self.marks, |m| m.skip(id))
    }

    /// Was this reminder cancelled (by id, or with its keeper's whole set)? A repeating reminder
    /// asks before it is written for its next time.
    pub fn was_cancelled(&self, keeper: &str, id: &str) -> bool {
        marked(&self.marks, |m| m.is_cancelled(keeper, id))
    }

    /// Stop every reminder of `keeper` (its memory was erased, or it was removed): none of them
    /// fires, and "snooze" no longer brings its last one back (FIX-0074). Returns how many.
    pub fn forget_keeper(&self, keeper: &str) -> usize {
        let mine = slot(keeper, "");
        let theirs: Vec<String> = self.scheduled.lock().map(|s| s.iter().filter(|key| key.starts_with(&mine)).cloned().collect()).unwrap_or_default();
        marked(&self.marks, |m| m.cancelled.extend(theirs.iter().cloned()));
        if let Ok(mut l) = self.last.lock() {
            if l.as_ref().is_some_and(|r| r.keeper == keeper) {
                *l = None;
            }
        }
        if let Ok(mut l) = self.set_last.lock() {
            if l.as_ref().is_some_and(|(r, _)| r.keeper == keeper) {
                *l = None;
            }
        }
        theirs.len()
    }

    /// The reminder that fired most recently, if any (snoozing brings it back).
    pub fn last_fired(&self) -> Option<Reminder> {
        self.last.lock().ok()?.clone()
    }

    /// The person set this reminder, or moved or snoozed one to it: "it" for a while. Only those
    /// verbs call this; a repeating reminder coming round on its own never does.
    pub fn note_set(&self, reminder: &Reminder) {
        if let Ok(mut l) = self.set_last.lock() {
            *l = Some((reminder.clone(), time::now()));
        }
    }

    /// The reminder set or moved last, and when.
    pub fn last_set(&self) -> Option<(Reminder, DateTime<Utc>)> {
        self.set_last.lock().ok()?.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // G33.2: moving a reminder to the time it is already due is not a move.
    #[test]
    fn clock_a_reminder_moved_to_its_own_time_is_already_set() {
        let at = time::now() + chrono::Duration::hours(3);
        let r = Reminder::new("stretch", &time::iso(at), &time::now_iso());
        assert!(already_due_at(&r, time::parse_iso(&r.due_at).unwrap()));
        assert_eq!(Reminder::new("stretch", &r.due_at, &time::now_iso()).id, r.id, "the same words at the same time are the same id");
        assert!(!already_due_at(&r, time::parse_iso(&r.due_at).unwrap() + chrono::Duration::minutes(1)));
    }

    #[test]
    fn clock_a_cancelled_repeating_reminder_does_not_come_round() {
        let s = Scheduler::new(|_| {});
        assert!(!s.was_cancelled("k", "a"));
        assert_eq!(s.cancel("a"), Cancelled::Before);
        assert!(s.was_cancelled("k", "a"), "come_round asks this before writing its next time");
        s.forget_keeper("k");
        assert!(!s.was_cancelled("k", "z"), "a keeper's set covers only what was scheduled");
    }
    use serde_json::json;

    // FIX-0074: a removed keeper's reminder, or one whose memory was erased, went off anyway
    // (and a repeating one wrote itself back into the erased memory).
    #[tokio::test]
    async fn a_forgotten_keepers_reminders_never_fire() {
        let fired = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = fired.clone();
        let clock = Scheduler::new(move |r| seen.lock().unwrap().push(r.keeper.clone()));
        // Due times are written in whole seconds, so "now + 300 ms" could round down into the
        // past and fire before forget_keeper ran (FIX-0084): 2 s ahead stays ahead after rounding.
        let soon = time::iso(time::now() + Duration::seconds(2));
        for keeper in ["keeper-a", "keeper-b"] {
            clock.schedule(Reminder::new("stretch", &soon, &time::now_iso()).repeating("", keeper));
        }
        assert_eq!(clock.forget_keeper("keeper-a"), 1);
        // Wait for the other keeper's reminder, then a little more so a wrongly kept one of
        // keeper-a's would have fired too.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while fired.lock().unwrap().is_empty() && std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        // The same words at the same time in two keepers (one id): forgetting one stops only its own.
        assert_eq!(*fired.lock().unwrap(), ["keeper-b"], "only the other keeper's reminder went off");
        assert_eq!(clock.last_fired().map(|r| r.keeper), Some("keeper-b".into()));
        clock.forget_keeper("keeper-b");
        assert!(clock.last_fired().is_none(), "snooze has nothing of a forgotten keeper's to bring back");
    }

    // FIX-0084: a due time is written in whole seconds, so a moment less than a second ahead
    // can round down into the past (and fire at once).
    #[test]
    fn a_due_time_is_written_in_whole_seconds() {
        let t = time::parse_iso("2026-12-11T10:00:00.900Z").unwrap();
        assert_eq!(time::iso(t), "2026-12-11T10:00:00Z");
        assert!(time::parse_iso(&time::iso(t)).unwrap() < t);
    }

    // FIX-0069: a reminder that names a day ("tomorrow at 9 am", "on Friday at 2 pm").
    #[test]
    fn a_named_day_is_the_next_one_with_that_name() {
        let wednesday = chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        assert_eq!(day_named("today", wednesday), Some(wednesday));
        assert_eq!(day_named("Tomorrow", wednesday), chrono::NaiveDate::from_ymd_opt(2026, 12, 10));
        assert_eq!(day_named("friday", wednesday), chrono::NaiveDate::from_ymd_opt(2026, 12, 11));
        assert_eq!(day_named("monday", wednesday), chrono::NaiveDate::from_ymd_opt(2026, 12, 14));
        assert_eq!(day_named("wednesday", wednesday), Some(wednesday), "today's own name is today");
        assert_eq!(day_named("someday", wednesday), None);
    }

    #[test]
    fn a_day_and_a_time_come_due_then_and_a_time_gone_is_refused() {
        let local = |d: u32, h: u32| Local.with_ymd_and_hms(2026, 12, d, h, 0, 0).earliest().unwrap().with_timezone(&Utc);
        let now = local(9, 10); // Wednesday, 10 am
        assert_eq!(due_time(&json!({ "atLocal": "09:00", "onDay": "tomorrow" }), now), Some(local(10, 9)));
        assert_eq!(due_time(&json!({ "atLocal": "14:00", "onDay": "friday" }), now), Some(local(11, 14)));
        assert_eq!(due_time(&json!({ "atLocal": "20:00", "onDay": "today" }), now), Some(local(9, 20)));
        assert_eq!(due_time(&json!({ "atLocal": "09:00", "onDay": "today" }), now), None, "9 am today is gone");
        assert_eq!(due_time(&json!({ "atLocal": "09:00", "onDay": "wednesday" }), now), Some(local(16, 9)), "next Wednesday");
        assert_eq!(due_time(&json!({ "atLocal": "09:00", "onDay": "someday" }), now), None);
    }

    #[test]
    fn a_hold_delays_a_due_reminder_only_until_it_ends() {
        let now = Utc.with_ymd_and_hms(2026, 11, 25, 15, 0, 0).unwrap();
        assert_eq!(held_for(None, now), None, "no hold: delivered");
        assert_eq!(held_for(Some(now - Duration::seconds(1)), now), None, "a hold that ended: delivered");
        assert_eq!(held_for(Some(now + Duration::minutes(20)), now), Some(HOLD_CHECK), "waits in short steps, so a hold lifted early is noticed");
        assert_eq!(held_for(Some(now + Duration::seconds(2)), now), Some(std::time::Duration::from_secs(2)));
    }

    #[test]
    fn a_repeating_reminder_comes_round_at_the_same_clock_time() {
        use chrono::{Datelike, Timelike};
        // A Friday at 09:00 local.
        let friday = Local.with_ymd_and_hms(2026, 11, 27, 9, 0, 0).unwrap().with_timezone(&Utc);
        let local = |t: DateTime<Utc>| t.with_timezone(&Local);
        assert_eq!(local(next_due(friday, "daily").unwrap()).day(), 28);
        let monday = local(next_due(friday, "weekdays").unwrap());
        assert_eq!((monday.day(), monday.weekday().number_from_monday(), monday.hour()), (30, 1, 9), "Friday's weekday reminder comes back on Monday at 9");
        assert_eq!(local(next_due(friday, "weekly").unwrap()).day(), 4);
        assert_eq!(next_due(friday, ""), None);
        assert_eq!(repeat_of(&json!({"repeat": "Daily"})).unwrap(), "daily");
        assert_eq!(repeat_of(&json!({})).unwrap(), "");
        assert!(repeat_of(&json!({"repeat": "hourly"})).is_err());
        assert_eq!(repeat_words("weekdays"), " every weekday");
    }

    #[test]
    fn relative_and_clock_times() {
        let now = Utc.with_ymd_and_hms(2026, 11, 25, 15, 0, 0).unwrap();
        assert_eq!(due_time(&json!({"inSeconds": 600}), now), Some(now + Duration::minutes(10)));
        assert_eq!(due_time(&json!({"inSeconds": 0}), now), None);
        assert_eq!(due_time(&json!({"inSeconds": LONGEST + 1}), now), None);
        let at = due_time(&json!({"atLocal": "09:30"}), now).unwrap();
        assert!(at > now && at <= now + Duration::days(1));
        assert_eq!(due_time(&json!({"atLocal": "25:00"}), now), None);
    }
}
