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

/// `remind` set this one, or a move put it at its new time: it is "it" for a while.
pub fn note_set(reminder: &Reminder) {
    if let Ok(mut last) = LAST_SET.lock() {
        *last = Some((reminder.clone(), time::now()));
    }
}

/// The reminder set lately that has been cancelled since: "cancel it" or "move it" again answers
/// that it is already cancelled, never falls through to some other reminder.
pub fn cancelled_lately(clock: &Scheduler) -> Option<Reminder> {
    let now = time::now();
    LAST_SET.lock().ok().and_then(|l| l.clone()).filter(|(r, at)| now - *at < RECENT && clock.was_cancelled(&r.keeper, &r.id)).map(|(r, _)| r)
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

    /// Both tests write the one shared LAST_SET: they take turns, or one reads the other's reminder.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    // G35.5 (FIX-0102): "cancel it" then "move it to <its own time>" was told "It's already set
    // for then", because the cancelled reminder was still "it".
    #[test]
    fn clock_a_cancelled_reminder_is_no_longer_it() {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let clock = Scheduler::new(|_| {});
        let r = Reminder::new("water the basil (recent test)", &time::iso(time::now() + Duration::hours(2)), &time::now_iso());
        note_set(&r);
        assert_eq!(recent(&clock).map(|(it, set)| (it.id, set)), Some((r.id.clone(), true)));
        clock.cancel(&r.id);
        assert!(recent(&clock).is_none_or(|(it, _)| it.id != r.id), "a cancelled reminder must not be \"it\"");
        // A second "cancel it" is told it is already cancelled, not handed another reminder.
        assert!(cancelled_lately(&clock).is_some_and(|gone| gone.id == r.id));
    }

    // FIX-0102 (review): a move makes the moved reminder "it", so moving again or cancelling acts
    // on the new time and the old one is never left behind.
    #[test]
    fn clock_a_moved_reminder_is_it_at_its_new_time() {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let clock = Scheduler::new(|_| {});
        let old = Reminder::new("call the vet (recent test)", &time::iso(time::now() + Duration::hours(2)), &time::now_iso());
        note_set(&old);
        let moved = Reminder::new(&old.text, &time::iso(time::now() + Duration::hours(3)), &time::now_iso());
        note_set(&moved);
        assert_eq!(recent(&clock).map(|(it, _)| it.id), Some(moved.id.clone()));
        assert!(cancelled_lately(&clock).is_none());
    }

    /// The body of `fn <name>` in `source`, up to its closing brace at the start of a line.
    fn body<'a>(source: &'a str, name: &str) -> &'a str {
        let from = source.find(&format!("fn {name}(")).expect(name);
        &source[from..from + source[from..].find("\n}\n").expect("end")]
    }

    // FIX-0102 (second review): the move path needs the app state, so this reads which function
    // makes a reminder "it": the move (again_at, also snooze) does; a repeating reminder coming
    // round after it fires must not (its next time would become "it" and "cancel it" would end it).
    #[test]
    fn clock_only_a_move_makes_the_new_time_it() {
        let actions = include_str!("actions.rs");
        assert!(body(actions, "again_at").contains("note_set("), "a moved reminder must become \"it\"");
        assert!(!body(actions, "come_round").contains("note_set("), "a repeat coming round must not become \"it\"");
    }
}
