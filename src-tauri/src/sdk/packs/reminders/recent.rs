//! "It": the reminder the person means by "move it to 3" or "cancel it", which is the one set or
//! gone off in the last `RECENT`, the newer of the two. A reminder cancelled since is never "it"
//! (G35.5: "move it" after "cancel it" was told "It's already set for then").

use chrono::Duration;

use super::clock::Scheduler;
use crate::kernel::time;
use crate::memory::Reminder;

/// How long "it" stays the reminder just set or just gone off.
const RECENT: Duration = Duration::minutes(15);

/// The reminder set last (`remind`), and when.
static LAST_SET: std::sync::LazyLock<std::sync::Mutex<Option<(Reminder, chrono::DateTime<chrono::Utc>)>>> = std::sync::LazyLock::new(Default::default);

/// `remind` set this one: it is "it" for a while.
pub fn note_set(reminder: &Reminder) {
    if let Ok(mut last) = LAST_SET.lock() {
        *last = Some((reminder.clone(), time::now()));
    }
}

/// "It", and whether it is still set (true) or has gone off (false). None when neither happened
/// lately, or when the one set lately has been cancelled since.
pub fn recent(clock: &Scheduler) -> Option<(Reminder, bool)> {
    let now = time::now();
    let set = LAST_SET.lock().ok().and_then(|l| l.clone()).filter(|(r, at)| now - *at < RECENT && !clock.was_cancelled(&r.keeper, &r.id));
    let fired = clock.last_fired().filter(|r| time::parse_iso(&r.due_at).is_some_and(|d| now - d < RECENT));
    match (set, fired) {
        (Some((s, _)), Some(f)) => Some(if time::parse_iso(&f.due_at) > time::parse_iso(&s.at) { (f, false) } else { (s, true) }),
        (Some((s, _)), None) => Some((s, true)),
        (None, Some(f)) => Some((f, false)),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // G35.5 (FIX-0102): "cancel it" then "move it to <its own time>" was told "It's already set
    // for then", because the cancelled reminder was still "it".
    #[test]
    fn clock_a_cancelled_reminder_is_no_longer_it() {
        let clock = Scheduler::new(|_| {});
        let r = Reminder::new("water the basil (recent test)", &time::iso(time::now() + Duration::hours(2)), &time::now_iso());
        note_set(&r);
        assert_eq!(recent(&clock).map(|(it, set)| (it.id, set)), Some((r.id.clone(), true)));
        clock.cancel(&r.id);
        assert!(recent(&clock).is_none_or(|(it, _)| it.id != r.id), "a cancelled reminder must not be \"it\"");
    }
}
