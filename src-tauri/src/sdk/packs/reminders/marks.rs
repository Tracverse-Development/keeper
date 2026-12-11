//! What the person cancelled or moved and what fired, decided under one lock (FIX-0096,
//! DESK-REMIND-RACE-001). The clock (`clock.rs`) fires only through `Marks::claim`.

use std::collections::HashSet;
use std::sync::Mutex;

use super::clock::slot;

/// What a cancel found: the reminder had not fired (it now never will), or it already went off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancelled {
    Before,
    AlreadyWent,
}

/// What the person cancelled and what fired, kept under ONE lock so that firing and cancelling
/// are decided one after the other, never both (DESK-REMIND-RACE-001): a reminder fires only if
/// no cancel came first, and a cancel learns whether it came too late.
#[derive(Default)]
pub(super) struct Marks {
    /// By id, or by slot (a keeper's whole set, `forget_keeper`).
    pub(super) cancelled: HashSet<String>,
    /// By id: the reminders that fired this session.
    fired: HashSet<String>,
    /// By id: reminders moved to another time. This time does not fire, but unlike a cancel a
    /// repeating one that already went off still comes round (moving is about one time only).
    skipped: HashSet<String>,
}

impl Marks {
    pub(super) fn is_cancelled(&self, keeper: &str, id: &str) -> bool {
        self.cancelled.contains(id) || self.cancelled.contains(&slot(keeper, id))
    }

    /// Fire this reminder now? Yes unless it was cancelled; once yes, a cancel learns it went off.
    pub(super) fn claim(&mut self, keeper: &str, id: &str) -> bool {
        if self.is_cancelled(keeper, id) || self.skipped.contains(id) {
            return false;
        }
        self.fired.insert(id.to_string());
        true
    }

    /// Never fire `id` (and, if it repeats, never bring it round again); say whether it already went.
    pub(super) fn cancel(&mut self, id: &str) -> Cancelled {
        self.cancelled.insert(id.to_string());
        self.went(id)
    }

    /// Do not fire `id` at this time (it was moved); a repeating one keeps its series.
    pub(super) fn skip(&mut self, id: &str) -> Cancelled {
        self.skipped.insert(id.to_string());
        self.went(id)
    }

    fn went(&self, id: &str) -> Cancelled {
        if self.fired.contains(id) {
            Cancelled::AlreadyWent
        } else {
            Cancelled::Before
        }
    }
}

/// The marks, even if a thread panicked holding them: a reminder must neither fire after a
/// cancel nor be lost because of an unrelated panic.
pub(super) fn marked<T>(marks: &Mutex<Marks>, f: impl FnOnce(&mut Marks) -> T) -> T {
    let mut guard = marks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(&mut guard)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    // DESK-REMIND-RACE-001: firing and cancelling are decided under one lock, never both.
    #[test]
    fn clock_a_cancel_and_a_fire_never_both_win() {
        let mut m = Marks::default();
        assert!(m.claim("k", "a"), "nothing cancelled it: it fires");
        assert_eq!(m.cancel("a"), Cancelled::AlreadyWent, "a cancel after it fired is told so");
        assert_eq!(m.cancel("b"), Cancelled::Before);
        assert!(!m.claim("k", "b"), "a cancel before it fired stops it");
        m.cancelled.insert(slot("k", "c"));
        assert!(!m.claim("k", "c"), "a keeper's whole set, cancelled by slot");
        assert!(m.claim("other", "c"), "only that keeper's");
    }

    #[test]
    fn clock_racing_threads_never_both_fire_and_cancel() {
        for round in 0..300 {
            let marks = Arc::new(Mutex::new(Marks::default()));
            let id = format!("r{round}");
            let start = Arc::new(std::sync::Barrier::new(2));
            let (m1, m2, i1, i2, b1, b2) = (marks.clone(), marks.clone(), id.clone(), id.clone(), start.clone(), start.clone());
            // Alternate which thread is spawned first, and release both together, so both orders happen.
            let fire = move || { b1.wait(); marked(&m1, |m| m.claim("k", &i1)) };
            let cancel = move || { b2.wait(); marked(&m2, |m| m.cancel(&i2)) };
            let (fired, cancelled) = if round % 2 == 0 {
                let f = std::thread::spawn(fire);
                let c = std::thread::spawn(cancel);
                (f.join().unwrap(), c.join().unwrap())
            } else {
                let c = std::thread::spawn(cancel);
                let f = std::thread::spawn(fire);
                (f.join().unwrap(), c.join().unwrap())
            };
            assert_eq!(fired, cancelled == Cancelled::AlreadyWent, "round {round}: it fired exactly when the cancel was told it went");
        }
        // Whichever order the threads ran in, the decision is one or the other; both orders are
        // also checked deterministically in clock_a_cancel_and_a_fire_never_both_win.
    }

    #[test]
    fn clock_a_moved_reminder_skips_this_time_but_keeps_its_series() {
        let mut m = Marks::default();
        assert_eq!(m.skip("a"), Cancelled::Before);
        assert!(!m.claim("k", "a"), "moved before it came due: the old time does not fire");
        assert!(m.claim("k", "b"));
        assert_eq!(m.skip("b"), Cancelled::AlreadyWent, "moved as it went off: it is told so");
        assert!(!m.is_cancelled("k", "b"), "moving is not cancelling: a repeating one still comes round");
    }
}
