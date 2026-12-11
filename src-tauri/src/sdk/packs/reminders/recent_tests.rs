//! The reminder resolver: every verb against every state (the table), then the same answers
//! read off a real clock, including a repeating reminder that really fires.

use chrono::Duration;

use super::*;
use crate::memory::Reminder;

const VERBS: [Verb; 4] = [Verb::Cancel, Verb::Move, Verb::Snooze, Verb::Tomorrow];

fn reminder(text: &str, due_in: Duration, set_ago: Duration) -> Reminder {
    let now = time::now();
    Reminder::new(text, &time::iso(now + due_in), &time::iso(now - set_ago))
}

/// One row: the clock's facts, then what each verb (cancel, move, snooze, tomorrow) must mean.
struct Row {
    state: &'static str,
    set: Option<(Reminder, DateTime<Utc>)>,
    fired: Option<Reminder>,
    cancelled: Vec<String>,
    expect: [It; 4],
}

// FIX-0102 class (FIX-0097, FIX-0100): what "it" means, for every verb and every state.
#[test]
fn clock_every_verb_means_the_right_reminder_in_every_state() {
    let now = time::now();
    let ahead = reminder("stretch", Duration::hours(2), Duration::minutes(2));
    let went = reminder("call the vet", Duration::minutes(-1), Duration::minutes(10));
    let daily = reminder("water the basil", Duration::minutes(-1), Duration::minutes(10)).repeating("daily", "");
    let moved = reminder("stretch", Duration::hours(3), Duration::zero());
    let snoozed = reminder("call the vet", Duration::minutes(10), Duration::zero());
    let old_fired = reminder("pay the rent", Duration::hours(-2), Duration::hours(3));
    let set_at = |m: i64| now - Duration::minutes(m);
    let rows = vec![
        Row { state: "active", set: Some((ahead.clone(), set_at(2))), fired: None, cancelled: vec![], expect: [It::Ahead(ahead.clone()), It::Ahead(ahead.clone()), It::Nothing, It::Nothing] },
        Row { state: "cancelled", set: Some((ahead.clone(), set_at(2))), fired: None, cancelled: vec![ahead.id.clone()], expect: [It::Cancelled(ahead.clone()), It::Cancelled(ahead.clone()), It::Nothing, It::Nothing] },
        Row { state: "fired", set: Some((went.clone(), set_at(10))), fired: Some(went.clone()), cancelled: vec![], expect: [It::Went(went.clone()), It::Went(went.clone()), It::Went(went.clone()), It::Went(went.clone())] },
        // Its next time is on the clock but was never noted as set: "it" stays the one that went off.
        Row { state: "repeating, fired, next time ahead", set: Some((daily.clone(), set_at(10))), fired: Some(daily.clone()), cancelled: vec![], expect: [It::Went(daily.clone()), It::Went(daily.clone()), It::Went(daily.clone()), It::Went(daily.clone())] },
        Row { state: "moved", set: Some((moved.clone(), set_at(0))), fired: None, cancelled: vec![ahead.id.clone()], expect: [It::Ahead(moved.clone()), It::Ahead(moved.clone()), It::Nothing, It::Nothing] },
        // Snoozed after it went off: cancel and move mean the snoozed one, snooze again the one that went.
        Row { state: "snoozed", set: Some((snoozed.clone(), set_at(0))), fired: Some(went.clone()), cancelled: vec![], expect: [It::Ahead(snoozed.clone()), It::Ahead(snoozed.clone()), It::Went(went.clone()), It::Went(went.clone())] },
        // Went off, then cancelled (from the list): cancel and move still mean the one that went
        // off; snooze and tomorrow say it was cancelled rather than bring it back.
        Row { state: "fired, then cancelled", set: Some((went.clone(), set_at(10))), fired: Some(went.clone()), cancelled: vec![went.id.clone()], expect: [It::Went(went.clone()), It::Went(went.clone()), It::Cancelled(went.clone()), It::Cancelled(went.clone())] },
        Row { state: "set long ago", set: Some((ahead.clone(), set_at(20))), fired: None, cancelled: vec![], expect: [It::Nothing, It::Nothing, It::Nothing, It::Nothing] },
        Row { state: "went off long ago", set: None, fired: Some(old_fired.clone()), cancelled: vec![], expect: [It::Nothing, It::Nothing, It::Went(old_fired.clone()), It::Went(old_fired.clone())] },
        Row { state: "nothing", set: None, fired: None, cancelled: vec![], expect: [It::Nothing, It::Nothing, It::Nothing, It::Nothing] },
    ];
    for row in rows {
        let cancelled = |r: &Reminder| row.cancelled.contains(&r.id);
        for (verb, expect) in VERBS.iter().zip(&row.expect) {
            assert_eq!(&resolve(*verb, row.set.clone(), row.fired.clone(), now, &cancelled), expect, "{verb:?} when {}", row.state);
        }
    }
}

// The same answers off a real clock: set, cancelled, moved, forgotten.
#[test]
fn clock_set_cancel_move_and_forget_change_what_it_means() {
    let clock = Scheduler::new(|_| {});
    let set = reminder("stretch", Duration::hours(2), Duration::zero()).repeating("", "keeper-a");
    clock.note_set(&set);
    assert_eq!(it(Verb::Cancel, &clock), It::Ahead(set.clone()));
    clock.cancel(&set.id);
    assert_eq!(it(Verb::Move, &clock), It::Cancelled(set.clone()), "a second \"cancel it\" or a \"move it\" is told it is cancelled");
    let moved = reminder("stretch", Duration::hours(3), Duration::zero()).repeating("", "keeper-a");
    clock.note_set(&moved);
    assert_eq!(it(Verb::Cancel, &clock), It::Ahead(moved));
    clock.forget_keeper("keeper-a");
    assert_eq!(it(Verb::Cancel, &clock), It::Nothing, "a forgotten keeper's reminder is never \"it\"");
}

// A daily reminder really fires and comes round through the real `round_again` (the clock's half
// of `come_round`): "cancel it", "move it" and "snooze" all mean the one that went off, never
// tomorrow's (577651c made the next time "it" there; this fails on that).
#[tokio::test]
async fn clock_a_repeating_reminder_that_fires_stays_it_not_its_next_time() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let clock = Scheduler::new(move |r| {
        let _ = tx.send(r);
    });
    // Two seconds ahead: due times are whole seconds (FIX-0084).
    let daily = reminder("water the basil", Duration::seconds(2), Duration::zero()).repeating("daily", "keeper-a");
    clock.note_set(&daily);
    clock.schedule(daily.clone());
    let went = tokio::time::timeout(std::time::Duration::from_secs(8), rx.recv()).await.expect("it fires").expect("one reminder");
    assert_eq!(went.id, daily.id);
    let tomorrow = super::super::actions::round_again(&clock, &went, "keeper-a").expect("a daily reminder comes round");
    assert!(time::parse_iso(&tomorrow.due_at) > time::parse_iso(&daily.due_at));
    for verb in VERBS {
        let meant = it(verb, &clock);
        assert_eq!(meant, It::Went(daily.clone()), "{verb:?}");
        assert_ne!(meant, It::Went(tomorrow.clone()));
    }
}
