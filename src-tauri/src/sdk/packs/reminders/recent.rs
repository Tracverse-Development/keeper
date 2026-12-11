//! "It": which reminder the person means by "cancel it", "move it to 3", "snooze" or "move it to
//! tomorrow". One resolver for every verb (FIX-0097, FIX-0100 and FIX-0102 were each a verb that
//! picked its reminder its own way). `resolve` is pure: it is handed what the clock knows (the
//! reminder set or moved last, the one fired last, which are cancelled) and answers with one `It`,
//! so every verb against every state is one table test. `it` reads those facts off the clock.
//!
//! The rules:
//! - cancel and move mean the reminder set, moved or gone off in the last `RECENT`, the newer of
//!   the two; one cancelled since is never "it", and saying so beats acting on another reminder;
//! - snooze and "move it to tomorrow" mean the reminder that went off last, however long ago;
//! - a repeating reminder coming round on its own never becomes "it" (only `Scheduler::note_set`
//!   does that, and only the verbs call it), so "it" after a daily reminder goes off is that
//!   reminder, never tomorrow's.

use chrono::{DateTime, Duration, Utc};

use super::clock::Scheduler;
use crate::kernel::time;
use crate::memory::Reminder;

/// How long "it" stays the reminder just set or just gone off, for cancel and move.
const RECENT: Duration = Duration::minutes(15);

/// What the person asked to do to "it".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verb {
    Cancel,
    Move,
    Snooze,
    Tomorrow,
}

/// The reminder a verb acts on, and its state.
#[derive(Debug, Clone, PartialEq)]
pub enum It {
    /// Still ahead: set or moved lately and not cancelled.
    Ahead(Reminder),
    /// Gone off (a repeating one's next time may be ahead).
    Went(Reminder),
    /// The one meant was cancelled: say so, never act on another reminder in its place.
    Cancelled(Reminder),
    /// Nothing lately.
    Nothing,
}

/// What `verb` means by "it", from the clock's facts: `set` (set or moved last, and when),
/// `fired` (gone off last) and `cancelled` (the clock's marks).
pub fn resolve(verb: Verb, set: Option<(Reminder, DateTime<Utc>)>, fired: Option<Reminder>, now: DateTime<Utc>, cancelled: &dyn Fn(&Reminder) -> bool) -> It {
    if matches!(verb, Verb::Snooze | Verb::Tomorrow) {
        return match fired {
            Some(f) if cancelled(&f) => It::Cancelled(f),
            Some(f) => It::Went(f),
            None => It::Nothing,
        };
    }
    let set = set.filter(|(_, at)| now - *at < RECENT).map(|(r, _)| r);
    let fired = fired.filter(|f| time::parse_iso(&f.due_at).is_some_and(|due| now - due < RECENT));
    let live = set.clone().filter(|s| !cancelled(s));
    match (live, fired) {
        (Some(s), Some(f)) => if time::parse_iso(&f.due_at) > time::parse_iso(&s.at) { It::Went(f) } else { It::Ahead(s) },
        (Some(s), None) => It::Ahead(s),
        (None, Some(f)) => It::Went(f),
        (None, None) => set.map_or(It::Nothing, It::Cancelled),
    }
}

/// What `verb` means by "it" right now, on this clock.
pub fn it(verb: Verb, clock: &Scheduler) -> It {
    resolve(verb, clock.last_set(), clock.last_fired(), time::now(), &|r| clock.was_cancelled(&r.keeper, &r.id))
}

#[cfg(test)]
#[path = "recent_tests.rs"]
mod tests;
