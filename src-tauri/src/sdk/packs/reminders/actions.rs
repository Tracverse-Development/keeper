//! What happens to a reminder after it is set: it comes round again when it repeats, it can be
//! snoozed once it has fired ("snooze", "snooze for 15 minutes"), and it can be deleted from the
//! list (erased from the keeper's graph, and it will not fire). A reminder snoozed a second time
//! offers to move it to tomorrow ("move it to tomorrow": 9 in the morning). "Move it to 3", "make
//! it 4:30 pm" moves the reminder just set or just gone off (`recent::it`) to that time.

use std::sync::OnceLock;

use chrono::Duration;
use regex::Regex;
use tauri::State;

use super::clock::next_due;
use super::recent::{it, It, Verb};
use crate::kernel::{time, DeskError, Result};
use crate::memory::{Record, Reminder};
use crate::state::AppState;

const DEFAULT_SNOOZE: i64 = 10;
const MAX_SNOOZE: i64 = 240;
/// The hour "move it to tomorrow" sets a reminder for.
const TOMORROW_HOUR: u32 = 9;

/// How many times each reminder (by its words) was snoozed today; in memory only.
static SNOOZED: std::sync::LazyLock<std::sync::Mutex<(Option<chrono::NaiveDate>, std::collections::HashMap<String, u32>)>> = std::sync::LazyLock::new(Default::default);

/// Counts one more snooze of `text` today and returns the count (a new day starts from zero).
fn count_snooze(text: &str) -> u32 {
    let Ok(mut seen) = SNOOZED.lock() else { return 1 };
    let today = chrono::Local::now().date_naive();
    if seen.0 != Some(today) {
        *seen = (Some(today), Default::default());
    }
    let n = seen.1.entry(text.to_lowercase()).or_insert(0);
    *n += 1;
    *n
}

/// What a snooze adds once the same reminder was put off before today.
pub fn snoozed_again(count: u32) -> Option<String> {
    (count >= 2).then(|| format!(" That's {count} snoozes today. If now isn't a good time, say \"move it to tomorrow\"."))
}

/// A repeating reminder that fired (or was announced as missed) is written for its next time
/// (the first one still in the future), in its keeper's memory, and scheduled. Its past
/// occurrence stays in the graph as history; one that does not repeat ends here.
pub async fn come_round(state: &AppState, fired: &Reminder) {
    let Ok(keeper) = state.keeper_or_active(&fired.keeper) else { return };
    let Ok(memory) = state.memory_for(&keeper) else { return };
    if let Some(again) = round_again(&state.reminders, fired, &keeper.id) {
        memory.write(&again).await;
    }
}

/// The clock's half of a repeat coming round: its next time, on the clock, unless it was
/// cancelled while it was being said (DESK-REMIND-RACE-001) or does not repeat. It never makes the
/// next time "it" (`recent`): the person still means the one that went off.
pub fn round_again(clock: &super::Scheduler, fired: &Reminder, keeper_id: &str) -> Option<Reminder> {
    if clock.was_cancelled(&fired.keeper, &fired.id) {
        return None;
    }
    let next = next_after(fired, time::now())?;
    let again = Reminder::new(&fired.text, &time::iso(next), &time::now_iso()).repeating(&fired.repeat, keeper_id);
    clock.schedule(again.clone());
    Some(again)
}

/// The next time a repeating reminder is due AFTER `now` (a reminder missed for days comes
/// back once, at its next time, not once for every day missed). None when it does not repeat.
pub fn next_after(reminder: &Reminder, now: chrono::DateTime<chrono::Utc>) -> Option<chrono::DateTime<chrono::Utc>> {
    let mut next = next_due(time::parse_iso(&reminder.due_at)?, &reminder.repeat)?;
    // At most a year of steps: a reminder older than that is not chased further.
    for _ in 0..366 {
        if next > now {
            return Some(next);
        }
        next = next_due(next, &reminder.repeat)?;
    }
    None
}

/// Reminders that came due while Keeper was closed are said once, at start, in one line; older
/// than this many hours they are dropped silently (yesterday's reminder is noise today).
const MISSED_HOURS: i64 = 24;
const PREFIXES: &str = "PREFIX desk: <https://umojaark.com/ns/desk#> PREFIX schema: <http://schema.org/> PREFIX prov: <http://www.w3.org/ns/prov#> ";

/// The words for the reminders that were missed ("While I was closed, 2 reminders came due:
/// call Maya; stretch."); None when there were none.
pub fn missed_words(texts: &[String]) -> Option<String> {
    match texts {
        [] => None,
        [one] => Some(format!("While I was closed, a reminder came due: {}.", one.trim_end_matches('.'))),
        many => Some(format!("While I was closed, {} reminders came due: {}.", many.len(), many.iter().map(|t| t.trim_end_matches('.')).collect::<Vec<_>>().join("; "))),
    }
}

/// When Keeper was last known to be running, kept in a small file touched every minute, so
/// "what came due while I was closed" has a real start. Nothing else is kept in it.
fn alive_file() -> std::path::PathBuf {
    crate::kernel::paths::app_home().join("alive.txt")
}

/// The moment Keeper was last running (None on a first start, or when the file is unreadable).
pub fn last_alive() -> Option<chrono::DateTime<chrono::Utc>> {
    time::parse_iso(std::fs::read_to_string(alive_file()).ok()?.trim())
}

/// Note that Keeper is running now.
pub fn mark_alive() {
    let _ = crate::kernel::paths::write_private(&alive_file(), time::now_iso().as_bytes());
}

/// Was a reminder due at `due` missed: after Keeper was last running, not later than now, and
/// within the last day?
pub fn was_missed(due: chrono::DateTime<chrono::Utc>, closed_at: chrono::DateTime<chrono::Utc>, now: chrono::DateTime<chrono::Utc>) -> bool {
    due > closed_at && due <= now && now - due <= Duration::hours(MISSED_HOURS)
}

/// At start: this keeper's past-due reminders. Those that came due while Keeper was closed
/// (since `closed_at`, within a day) are returned to be said; every repeating one comes round for
/// its next time. Nothing is erased: past reminders stay in the graph as history.
pub async fn settle_missed(state: &AppState, keeper_id: &str, closed_at: Option<chrono::DateTime<chrono::Utc>>) -> Vec<String> {
    let Ok(keeper) = state.keeper_or_active(keeper_id) else { return vec![] };
    let Ok(memory) = state.memory_for(&keeper) else { return vec![] };
    let sparql = format!("{PREFIXES}SELECT ?r ?text ?due ?at ?repeat WHERE {{ ?r a desk:Reminder ; schema:text ?text ; desk:dueAt ?due ; prov:generatedAtTime ?at . OPTIONAL {{ ?r desk:repeat ?repeat }} }} ORDER BY DESC(?due) LIMIT 200");
    let Ok(rows) = memory.client().query(memory.place(), &sparql, crate::dkg::Layer::Working).await else { return vec![] };
    let now = time::now();
    let cell = |r: &crate::dkg::Row, k: &str| r.get(k).cloned().unwrap_or_default();
    let mut said = Vec::new();
    for r in &rows {
        let Some(due) = time::parse_iso(&cell(r, "due")) else { continue };
        if due > now {
            continue;
        }
        let past = Reminder { id: cell(r, "r").rsplit(':').next().unwrap_or_default().to_string(), text: cell(r, "text"), due_at: cell(r, "due"), at: cell(r, "at"), repeat: cell(r, "repeat"), keeper: keeper.id.clone() };
        // Cancelled since launch (the startup pass can run after the window is up): never said, never round again.
        if state.reminders.was_cancelled(&keeper.id, &past.id) {
            continue;
        }
        // Said only when it came due while Keeper was closed, within the last day.
        if closed_at.is_some_and(|c| was_missed(due, c, now)) {
            said.push(past.text.clone());
        }
        // A repeating one always comes round, however long Keeper was closed (review finding:
        // after more than a day closed it never fired again). Its next record has the same id
        // whichever past occurrence it comes from, so writing it again changes nothing.
        if !past.repeat.is_empty() {
            come_round(state, &past).await;
        }
    }
    said
}

/// "move it to 3", "make it 4:30 pm", "change that to 17:00", "actually, 6pm": the hour and minute,
/// and whether am/pm was said (`{"hour", "minute", "half"?}`).
pub const MOVE: &str = r"(?i)^(?:actually,?\s+)?(?:please\s+)?(?:(?:move|change|push|make|set)\s+(?:it|that|this)(?:\s+(?:to|for))?\s+|(?:actually,?\s+)(?:at\s+)?)(\d{1,2})(?::(\d{2}))?\s*(?:([ap])\.?m\.?)?(?:\s+instead)?\s*[.!]?$";

pub fn move_words(said: &str) -> Option<serde_json::Value> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let c = RE.get_or_init(|| Regex::new(MOVE).expect("pattern")).captures(said.trim())?;
    let hour: u32 = c[1].parse().ok()?;
    let minute: u32 = c.get(2).map_or(Some(0), |m| m.as_str().parse().ok())?;
    (hour <= 23 && minute <= 59).then(|| serde_json::json!({ "hour": hour, "minute": minute, "half": c.get(3).map(|h| h.as_str().to_lowercase()) }))
}

/// Before this hour, a bare "3" or "12" is never the night: it is the afternoon (or noon).
const FIRST_MORNING_HOUR: u32 = 7;

/// The next moment at `hour:minute` after `now` (local): with am/pm as said; without, a bare hour
/// up to 12 is whichever of the morning or afternoon comes first ("move it to 3" at 1 pm is 3 pm),
/// but never the small hours: "move it to 3" at 4 pm is 3 pm tomorrow, not 3 am (FIX-0068).
pub fn next_at(hour: u32, minute: u32, half: Option<&str>, now: chrono::DateTime<chrono::Local>) -> Option<chrono::DateTime<chrono::Local>> {
    let hours: Vec<u32> = match half {
        Some(h) if (1..=12).contains(&hour) => vec![hour % 12 + if h == "p" { 12 } else { 0 }],
        Some(_) => return None,
        None if (1..=12).contains(&hour) => [hour % 12, hour % 12 + 12].into_iter().filter(|h| *h >= FIRST_MORNING_HOUR).collect(),
        None => vec![hour],
    };
    let today = now.date_naive();
    let mut times: Vec<_> = [today, today.succ_opt()?].iter().flat_map(|d| hours.iter().filter_map(move |h| d.and_hms_opt(*h, minute, 0))).filter_map(|t| t.and_local_timezone(chrono::Local).earliest()).filter(|t| *t > now).collect();
    times.sort();
    times.first().copied()
}

/// "Move it to 3": the reminder set or gone off lately (`recent::it`, the newer of the two) is
/// taken off the clock and out of memory, and set again at the new time.
pub async fn move_to(state: &AppState, input: &serde_json::Value) -> Result<String> {
    let now = time::now();
    let (reminder, still_set) = match it(Verb::Move, &state.reminders) {
        It::Ahead(r) => (r, true),
        It::Went(r) => (r, false),
        It::Cancelled(gone) => return Ok(format!("The reminder to {} was cancelled, so there's nothing to move. Say it again with a time to set it anew.", gone.text.trim_end_matches('.'))),
        It::Nothing => return Ok("There's no reminder to move just now. Say which one, like: remind me to call Maya at 3 pm.".into()),
    };
    let hour = input["hour"].as_u64().and_then(|h| u32::try_from(h).ok()).unwrap_or(99);
    let minute = input["minute"].as_u64().and_then(|m| u32::try_from(m).ok()).unwrap_or(0);
    let Some(at) = next_at(hour, minute, input["half"].as_str(), now.with_timezone(&chrono::Local)) else { return Ok("That isn't a time I can set.".into()) };
    let (at, text) = (at.with_timezone(&chrono::Utc), reminder.text.trim_end_matches('.').to_string());
    if super::clock::already_due_at(&reminder, at) { return Ok(format!("It's already set for then: I'll remind you to {text} {}.", crate::sdk::agenda::when_words(at, now))); }
    // Moving moves this one time; a repeating reminder's series carries on, as in a calendar
    // (DEC: DESK-REMIND-MOVE-001). The old time must not fire: off the clock first, then out of
    // memory, unless it went off in the meantime (then it stays as history, and the firing
    // brings its series round as usual).
    let skipped = if still_set { Some(state.reminders.skip(&reminder.id)) } else { None };
    if skipped == Some(super::clock::Cancelled::Before) {
        if let Ok(memory) = state.memory_for(&state.keeper_or_active(&reminder.keeper)?) {
            let _ = memory.client().discard(memory.place(), &reminder.asset_name()).await;
        }
    }
    if move_writes_next_time(skipped) {
        // It will never fire now, so nothing else brings its next time round.
        come_round(state, &reminder).await;
    }
    again_at(state, &reminder, at).await?;
    Ok(format!("Moved. I'll remind you to {text} {}.", crate::sdk::agenda::when_words(at, now)))
}

/// Whether a move writes the series' next time itself: only when it stopped the old time before
/// it fired (`skip` said Before). When the old time already went off (`AlreadyWent`) or had gone
/// off before the move (`None`: it was not still set), its firing brings the next time round.
fn move_writes_next_time(skipped: Option<super::clock::Cancelled>) -> bool {
    skipped == Some(super::clock::Cancelled::Before)
}

/// "move it to tomorrow", "push that to tomorrow morning": the reminder that went off, at 9 tomorrow.
pub const TOMORROW: &str = r"(?i)^(?:please\s+)?(?:move|push|put|snooze|save)\s+(?:it|that|this)(?:\s+off)?\s+(?:to|until|till|for)\s+tomorrow(?:\s+morning)?\s*[.!]?$|^(?:please\s+)?remind me (?:again\s+)?tomorrow(?:\s+morning)?\s*[.!]?$";

/// Whether the words move the reminder that went off to tomorrow.
pub fn to_tomorrow_words(said: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(TOMORROW).expect("pattern")).is_match(said.trim())
}

/// "snooze", "snooze it for 15 minutes", "remind me again in 20 minutes".
pub const SNOOZE: &str = r"(?i)^(?:please\s+)?(?:snooze(?:\s+(?:it|that))?(?:\s+(?:for\s+)?(\d{1,3})\s*(?:min(?:ute)?s?)?)?|remind me again(?:\s+in\s+(\d{1,3})\s*(?:min(?:ute)?s?))?)\s*[.!]?$";

/// The minutes a snooze asks for (absent: the default); None when out of range.
pub fn snooze_minutes(said: &str) -> Option<Option<i64>> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let c = RE.get_or_init(|| Regex::new(SNOOZE).expect("pattern")).captures(said.trim())?;
    Some(match c.get(1).or_else(|| c.get(2)) {
        Some(m) => m.as_str().parse().ok().filter(|n| (1..=MAX_SNOOZE).contains(n)),
        None => Some(DEFAULT_SNOOZE),
    })
}

/// Snooze: the reminder that fired last comes back in `minutes` (None: more than snoozing
/// allows, said rather than set). The `snooze` ability's work (`super::ABILITIES`).
pub async fn snooze(state: &AppState, minutes: Option<i64>) -> Result<String> {
    let Some(minutes) = minutes else { return Ok(format!("I can snooze for up to {MAX_SNOOZE} minutes.")) };
    let last = match it(Verb::Snooze, &state.reminders) {
        It::Went(last) | It::Ahead(last) => last,
        It::Cancelled(gone) => return Ok(format!("The reminder to {} was cancelled, so there's nothing to snooze.", gone.text.trim_end_matches('.'))),
        It::Nothing => return Ok("There's no reminder to snooze: none has gone off since I started.".into()),
    };
    again_at(state, &last, time::now() + Duration::minutes(minutes)).await?;
    let more = snoozed_again(count_snooze(&last.text)).unwrap_or_default();
    Ok(format!("Snoozed. I'll remind you to {} again in {minutes} minute{}.{more}", last.text.trim_end_matches('.'), if minutes == 1 { "" } else { "s" }))
}

/// "Move it to tomorrow": the reminder that went off comes back at `TOMORROW_HOUR` tomorrow.
pub async fn to_tomorrow(state: &AppState) -> Result<String> {
    let last = match it(Verb::Tomorrow, &state.reminders) {
        It::Went(last) | It::Ahead(last) => last,
        It::Cancelled(gone) => return Ok(format!("The reminder to {} was cancelled, so there's nothing to move.", gone.text.trim_end_matches('.'))),
        It::Nothing => return Ok("There's no reminder to move: none has gone off since I started.".into()),
    };
    let day = chrono::Local::now().date_naive().succ_opt().unwrap_or_default();
    let Some(at) = day.and_hms_opt(TOMORROW_HOUR, 0, 0).and_then(|t| t.and_local_timezone(chrono::Local).earliest()) else { return Ok("I couldn't work out tomorrow morning's time.".into()) };
    again_at(state, &last, at.with_timezone(&chrono::Utc)).await?;
    Ok(format!("Moved. I'll remind you to {} tomorrow at {TOMORROW_HOUR} in the morning.", last.text.trim_end_matches('.')))
}

/// The reminder `last` once more, at `at`, in its keeper's memory and on the clock.
async fn again_at(state: &AppState, last: &Reminder, at: chrono::DateTime<chrono::Utc>) -> Result<()> {
    let keeper = state.keeper_or_active(&last.keeper)?;
    let memory = state.memory_for(&keeper)?;
    let again = Reminder::new(&last.text, &time::iso(at), &time::now_iso()).repeating("", &keeper.id);
    memory.write(&again).await;
    // The moved or snoozed one is "it" now: "move it to 5" or "cancel it" next acts on it.
    state.reminders.note_set(&again);
    state.reminders.schedule(again);
    Ok(())
}

/// Delete a reminder: it is erased from the keeper's graph and will not fire.
#[tauri::command]
pub async fn reminder_cancel(state: State<'_, AppState>, keeper: Option<String>, id: String) -> Result<()> {
    if id.len() != 16 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(DeskError::Invalid("That isn't a reminder.".into()));
    }
    let memory = state.memory_for(&state.keeper_or_active(keeper.as_deref().unwrap_or(""))?)?;
    // Not firing comes first: even if the node cannot erase it right now, it stays silent.
    state.reminders.cancel(&id);
    let name = Reminder { id, text: String::new(), due_at: String::new(), at: String::new(), repeat: String::new(), keeper: String::new() }.asset_name();
    memory.client().discard(memory.place(), &name).await
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESK-REMIND-MOVE-001: moving a repeating reminder moves that one time; the series carries
    // on, written exactly once, whether the move came before it was due or while it was firing.
    #[test]
    fn clock_moving_a_repeating_reminder_keeps_its_series_before_due_and_while_firing() {
        use super::super::{clock::Cancelled, marks::Marks};
        let now = time::now();
        let daily = Reminder::new("stretch", &time::iso(now + Duration::hours(2)), &time::iso(now)).repeating("daily", "k");
        let next = next_after(&daily, now).unwrap();
        assert_eq!(next, time::parse_iso(&daily.due_at).unwrap() + Duration::days(1), "the series' next time is tomorrow's");

        // Before it is due: the old time never fires, so the move writes the next time itself.
        let mut before = Marks::default();
        let skipped = before.skip(&daily.id);
        assert_eq!(skipped, Cancelled::Before);
        assert!(!before.claim("k", &daily.id), "the old time does not fire");
        assert!(move_writes_next_time(Some(skipped)), "so the move brings the series round");
        assert!(!before.is_cancelled("k", &daily.id), "and nothing stops come_round");

        // While it is firing: the firing brings the series round; the move must not do it twice.
        let mut firing = Marks::default();
        assert!(firing.claim("k", &daily.id));
        let skipped = firing.skip(&daily.id);
        assert_eq!(skipped, Cancelled::AlreadyWent);
        assert!(!move_writes_next_time(Some(skipped)), "the firing's come_round writes it, once");
        assert!(!firing.is_cancelled("k", &daily.id), "and come_round is not stopped by the move");
        assert!(!move_writes_next_time(None), "gone off before the move: its come_round already ran");
    }

    #[test]
    fn missed_reminders_are_said_in_one_line_and_a_repeating_one_comes_back_once() {
        assert_eq!(missed_words(&[]), None);
        assert_eq!(missed_words(&["call Maya.".into()]).unwrap(), "While I was closed, a reminder came due: call Maya.");
        assert_eq!(missed_words(&["call Maya".into(), "stretch".into()]).unwrap(), "While I was closed, 2 reminders came due: call Maya; stretch.");
        let now = time::now();
        let old = Reminder::new("stretch", &time::iso(now - Duration::days(5)), &time::iso(now - Duration::days(9))).repeating("daily", "k");
        let next = next_after(&old, now).unwrap();
        assert!(next > now && next <= now + Duration::days(1), "five days missed: one next time, within a day");
        let once = Reminder::new("call", &time::iso(now - Duration::hours(1)), &time::iso(now));
        assert_eq!(next_after(&once, now), None);
        // Missed = due after Keeper closed, not in the future, within a day.
        let closed = now - Duration::hours(3);
        assert!(was_missed(now - Duration::hours(1), closed, now));
        assert!(!was_missed(now - Duration::hours(4), closed, now), "it fired while Keeper was still open");
        assert!(!was_missed(now + Duration::minutes(5), closed, now), "still ahead");
        assert!(!was_missed(now - Duration::hours(30), now - Duration::hours(40), now), "older than a day is noise");
    }

    #[test]
    fn move_it_to_a_time_picks_the_next_one() {
        use chrono::TimeZone;
        assert_eq!(move_words("move it to 3"), Some(serde_json::json!({ "hour": 3, "minute": 0, "half": null })));
        assert_eq!(move_words("Make it 4:30 pm."), Some(serde_json::json!({ "hour": 4, "minute": 30, "half": "p" })));
        assert_eq!(move_words("actually, 6pm"), Some(serde_json::json!({ "hour": 6, "minute": 0, "half": "p" })));
        assert_eq!(move_words("change that to 17:00 instead"), Some(serde_json::json!({ "hour": 17, "minute": 0, "half": null })));
        assert_eq!(move_words("move it to the Documents folder"), None);
        assert_eq!(move_words("make it 3 pages long"), None);
        let one_pm = chrono::Local.with_ymd_and_hms(2026, 11, 28, 13, 0, 0).unwrap();
        let hour = |h, half| next_at(h, 0, half, one_pm).map(|t| t.format("%d %H:%M").to_string());
        assert_eq!(hour(3, None).as_deref(), Some("28 15:00"), "3 at 1 pm is this afternoon");
        assert_eq!(hour(11, None).as_deref(), Some("28 23:00"));
        assert_eq!(hour(9, Some("a")).as_deref(), Some("29 09:00"), "9 am has passed: tomorrow");
        assert_eq!(hour(17, None).as_deref(), Some("28 17:00"));
        assert_eq!(hour(13, Some("p")), None);
        // FIX-0068: "move it to 3" at 4:26 pm became 3 am tomorrow.
        let four_pm = chrono::Local.with_ymd_and_hms(2026, 12, 9, 16, 26, 0).unwrap();
        let later = |h, half| next_at(h, 0, half, four_pm).map(|t| t.format("%d %H:%M").to_string());
        assert_eq!(later(3, None).as_deref(), Some("10 15:00"), "3 after 3 pm is tomorrow afternoon");
        assert_eq!(later(3, Some("a")).as_deref(), Some("10 03:00"), "3 am when said");
        assert_eq!(later(12, None).as_deref(), Some("10 12:00"), "a bare 12 is noon");
        assert_eq!(later(8, None).as_deref(), Some("09 20:00"));
    }

    #[test]
    fn a_second_snooze_offers_tomorrow() {
        assert_eq!(snoozed_again(1), None);
        assert_eq!(snoozed_again(2).unwrap(), " That's 2 snoozes today. If now isn't a good time, say \"move it to tomorrow\".");
        assert_eq!(count_snooze("Stretch"), 1);
        assert_eq!(count_snooze("stretch"), 2, "the same reminder, whatever the case");
        for said in ["move it to tomorrow", "Push that to tomorrow morning.", "remind me tomorrow", "snooze it until tomorrow"] {
            assert!(to_tomorrow_words(said), "{said}");
        }
        assert!(!to_tomorrow_words("move the meeting to tomorrow"), "an event is the mind's");
        assert_eq!(snooze_minutes("move it to tomorrow"), None, "not a snooze in minutes");
    }

    #[test]
    fn the_words_that_snooze_and_how_long() {
        assert_eq!(snooze_minutes("snooze"), Some(Some(DEFAULT_SNOOZE)));
        assert_eq!(snooze_minutes("Snooze it for 15 minutes."), Some(Some(15)));
        assert_eq!(snooze_minutes("snooze 5"), Some(Some(5)));
        assert_eq!(snooze_minutes("remind me again in 20 min"), Some(Some(20)));
        assert_eq!(snooze_minutes("snooze for 999 minutes"), Some(None), "too long is said, not set");
        assert_eq!(snooze_minutes("remind me to call Maya"), None, "a new reminder goes to the mind");
        assert_eq!(snooze_minutes("what does snooze mean"), None);
    }
}
