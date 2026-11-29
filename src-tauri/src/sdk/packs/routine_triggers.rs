//! Routines that run by themselves: a routine (`routines`) may carry one trigger, set and taken off
//! by words (the `routine-trigger` ability, instant-only):
//!
//!   "run my garden check every day at 7am"        a time of day (every day, or weekdays only)
//!   "run my Friday tidy every weekday at 5:30 pm"
//!   "run my evening routine when I get home"      joining the network the Mac is on now
//!   "run my focus setup when I open Xcode"        an app opening
//!   "stop running my garden check by itself"      only when asked again
//!
//! [`TRIGGERS`] watches for them and, when one fires, asks the window to run the routine
//! (`routine://due`), which sends "run my …" as an ordinary turn: the same request, the same plan
//! to approve before anything on the computer changes. A routine can never do more by itself than
//! the person could ask for by typing it.
//!
//! A network is known by a fingerprint of its router (`platform::network_fingerprint`), never its
//! name or address, so "when I get home" has to be said while at home. A time missed while the
//! Mac slept is skipped (`WINDOW`), not run late: a routine acts, a brief only talks.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Duration as StdDuration;

use chrono::{DateTime, Datelike, Duration, Local, NaiveTime, Weekday};
use regex::Regex;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use super::super::watch::{Notice, Watch};
use super::super::{input, instant, Ability, Access, Cx, Done, Instant, ALL};
use crate::kernel::{events, Result};
use crate::memory::routines::{clean_name, id_of};
use crate::state::AppState;

pub const ABILITIES: &[Ability] = &[Ability {
    id: "routine-trigger",
    how: "\"run my garden check every day at 7am\", \"… when I get home\", \"… when I open Xcode\", \"stop running my garden check by itself\": a routine runs by itself",
    access: Access::Memory,
    platforms: ALL, modes: &[], instant: Instant::Only(trigger_words),
    run: |input, cx| Box::pin(set(input, cx)),
}];

/// The watch, listed in `registry::WATCHES`.
pub const TRIGGERS: Watch = Watch { id: "routine-triggers", every: StdDuration::from_secs(30), tick: |app| Box::pin(look(app)) };

/// How long after its time a timed routine may still start (the watch looks every 30 s).
const WINDOW: Duration = Duration::minutes(10);
/// How long the routines read from memory are trusted before they are read again.
const FRESH: StdDuration = StdDuration::from_secs(120);

/// When a routine runs by itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Trigger {
    Daily { at: NaiveTime, weekdays: bool },
    Network { id: String, label: String },
    App(String),
}

impl Trigger {
    /// As kept in the routine's record (`desk:trigger`).
    pub fn text(&self) -> String {
        match self {
            Trigger::Daily { at, weekdays } => format!("{} {}", if *weekdays { "weekdays" } else { "daily" }, at.format("%H:%M")),
            Trigger::Network { id, label } => format!("network {id} {label}"),
            Trigger::App(name) => format!("app {name}"),
        }
    }

    /// Read back from the record; None for anything this build does not know.
    pub fn parse(text: &str) -> Option<Trigger> {
        let (kind, rest) = text.trim().split_once(' ')?;
        match kind {
            "daily" | "weekdays" => Some(Trigger::Daily { at: NaiveTime::parse_from_str(rest, "%H:%M").ok()?, weekdays: kind == "weekdays" }),
            "network" => {
                let (id, label) = rest.split_once(' ').unwrap_or((rest, "this network"));
                Some(Trigger::Network { id: id.to_string(), label: label.to_string() })
            }
            "app" if !rest.trim().is_empty() => Some(Trigger::App(rest.trim().to_string())),
            _ => None,
        }
    }

    /// "every day at 7:00 AM", "when you get home", "when Xcode opens".
    pub fn words(&self) -> String {
        match self {
            Trigger::Daily { at, weekdays } => format!("every {} at {}", if *weekdays { "weekday" } else { "day" }, at.format("%-I:%M %p")),
            Trigger::Network { label, .. } if label == "home" => "whenever you get home".into(),
            Trigger::Network { .. } => "whenever you join this network again".into(),
            Trigger::App(name) => format!("whenever {name} opens"),
        }
    }
}

/// "7", "7am", "7:30", "7:30 pm", "19:00", "noon" → the time.
pub fn clock(text: &str) -> Option<NaiveTime> {
    static R: OnceLock<Regex> = OnceLock::new();
    let t = text.trim().to_lowercase().replace('.', "");
    if t == "noon" || t == "midday" {
        return NaiveTime::from_hms_opt(12, 0, 0);
    }
    let c = instant::pattern(&R, r"^(\d{1,2})(?::(\d{2}))?\s*(am|pm)?$").captures(&t)?;
    let mut hour: u32 = c[1].parse().ok()?;
    let minute: u32 = c.get(2).map_or(Some(0), |m| m.as_str().parse().ok())?;
    match c.get(3).map(|m| m.as_str()) {
        Some(_) if hour == 0 || hour > 12 => return None,
        Some("pm") if hour < 12 => hour += 12,
        Some("am") if hour == 12 => hour = 0,
        _ => {}
    }
    NaiveTime::from_hms_opt(hour, minute, 0)
}

const TIME: &str = r"(\d{1,2}(?::\d{2})?\s*(?:a\.?m\.?|p\.?m\.?)?|noon|midday)";
const NAME: &str = r"(?:my\s+|the\s+)?(.{2,60}?)(?:\s+routine)?";

/// What the words ask: `{ "name", "when": "daily|weekdays|home|network|app|off", "at"?, "app"? }`.
fn trigger_words(said: &str) -> Option<serde_json::Value> {
    static TIMED: OnceLock<Regex> = OnceLock::new();
    static PLACE: OnceLock<Regex> = OnceLock::new();
    static APP: OnceLock<Regex> = OnceLock::new();
    static OFF: OnceLock<Regex> = OnceLock::new();
    let said = said.trim();
    let timed = format!(r"(?i)^(?:please\s+)?(?:run|do|start)\s+{NAME}\s+(?:every\s+(day|morning|evening|night|weekday)\s+at\s+{TIME}|(?:daily\s+)?at\s+{TIME}\s+(?:every\s+(day|morning|evening|night|weekday)|daily|on\s+(weekdays)))\s*[.!]?$");
    if let Some(c) = instant::pattern(&TIMED, &timed).captures(said) {
        let every = c.get(2).or(c.get(5)).or(c.get(6)).map(|m| m.as_str().to_lowercase()).unwrap_or_default();
        let time = c.get(3).or(c.get(4))?;
        let mut at = clock(time.as_str())?;
        // "every evening at 7" means 7 in the evening.
        if ["evening", "night"].contains(&every.as_str()) && at.format("%H").to_string().parse::<u32>().ok()? < 12 && !time.as_str().to_lowercase().contains('m') {
            at += Duration::hours(12);
        }
        let when = if every.starts_with("weekday") { "weekdays" } else { "daily" };
        return Some(json!({ "name": clean_name(&c[1])?, "when": when, "at": at.format("%H:%M").to_string() }));
    }
    let place = format!(r"(?i)^(?:please\s+)?(?:run|do|start)\s+{NAME}\s+when(?:ever)?\s+i\s+(?:(get|come|arrive|am|'m)\s+(?:back\s+)?home|(?:join|connect\s+to|am\s+on|'m\s+on)\s+this\s+(?:wi-?fi|network))\s*[.!]?$");
    if let Some(c) = instant::pattern(&PLACE, &place).captures(said) {
        return Some(json!({ "name": clean_name(&c[1])?, "when": if c.get(2).is_some() { "home" } else { "network" } }));
    }
    let app = format!(r"(?i)^(?:please\s+)?(?:run|do|start)\s+{NAME}\s+when(?:ever)?\s+(?:i\s+(?:open|start|launch)\s+(.{{2,40}}?)|(.{{2,40}}?)\s+(?:opens|starts))\s*[.!]?$");
    if let Some(c) = instant::pattern(&APP, &app).captures(said) {
        let name = c.get(2).or(c.get(3))?.as_str().trim().trim_start_matches("the ").to_string();
        return Some(json!({ "name": clean_name(&c[1])?, "when": "app", "app": name }));
    }
    let off = format!(r"(?i)^(?:please\s+)?(?:stop|don't|do\s+not)\s+(?:running|run)\s+{NAME}\s+(?:by\s+itself|automatically|on\s+its\s+own)\s*[.!]?$");
    let c = instant::pattern(&OFF, &off).captures(said)?;
    Some(json!({ "name": clean_name(&c[1])?, "when": "off" }))
}

/// The trigger the input asks for, read at this moment (a network is the one the Mac is on now).
async fn trigger_for(input: &serde_json::Value) -> std::result::Result<Option<Trigger>, &'static str> {
    Ok(Some(match input::text(input, "when").unwrap_or_default() {
        "off" => return Ok(None),
        "daily" | "weekdays" => Trigger::Daily { at: input::optional(input, "at").and_then(clock).ok_or("I didn't catch the time.")?, weekdays: input["when"] == "weekdays" },
        "app" => Trigger::App(input::optional(input, "app").ok_or("Which app?")?.to_string()),
        place => {
            let id = crate::platform::network_fingerprint().await.ok_or("I can't tell which network this Mac is on, so I couldn't recognise it later. If you're connected, macOS may be keeping the Wi-Fi name private: allow Keeper in System Settings, Privacy & Security, Location Services, then ask again.")?;
            Trigger::Network { id, label: if place == "home" { "home".into() } else { "this network".into() } }
        }
    }))
}

async fn set(input: &serde_json::Value, cx: &Cx<'_>) -> Result<Done> {
    let name = input::text(input, "name")?;
    let Ok(list) = cx.memory.routines().await else { return Ok(Done::said("I couldn't read your routines just now.")) };
    let Some(routine) = list.into_iter().find(|r| r.id == id_of(name)) else {
        return Ok(Done::said(format!("You have no routine called {name}. Save one first, like: save a routine called {name}: what's the weather")));
    };
    let trigger = match trigger_for(input).await {
        Ok(t) => t,
        Err(why) => return Ok(Done::said(why)),
    };
    let routine_name = routine.name.clone();
    let routine = routine.triggered(trigger.as_ref().map(Trigger::text));
    if cx.memory.save_routine(&routine).await.is_err() {
        return Ok(Done::said("I couldn't change that routine just now. Try again in a moment."));
    }
    forget_cached();
    Ok(Done::said(match trigger {
        None => format!("Done. {routine_name} runs only when you ask now."),
        Some(t @ Trigger::Network { .. }) => format!("Done. I'll run {routine_name} {}. I know this network by its router; its name isn't kept. Anything that changes your computer still shows its plan first.", t.words()),
        Some(t) => format!("Done. I'll run {routine_name} {}. Anything that changes your computer still shows its plan first.", t.words()),
    }))
}

/// What the watch remembers between looks (in memory only).
#[derive(Default)]
struct Seen {
    /// The routines with a trigger and when they were read.
    routines: Option<(std::time::Instant, Vec<(String, Trigger)>)>,
    network: Option<Option<String>>,
    apps: Option<HashSet<String>>,
    /// Each timed routine's last start (its id → the local day), so it starts once a day.
    started: HashMap<String, chrono::NaiveDate>,
}

static SEEN: LazyLock<Mutex<Seen>> = LazyLock::new(Mutex::default);

/// A routine's trigger was changed: read them again on the next look.
fn forget_cached() {
    if let Ok(mut seen) = SEEN.lock() {
        seen.routines = None;
    }
}

/// Whether the timed trigger starts at `now` (its time passed by less than `WINDOW`, the right
/// day, not yet started today).
pub fn time_due(at: NaiveTime, weekdays: bool, last: Option<chrono::NaiveDate>, now: DateTime<Local>) -> bool {
    let today = now.date_naive();
    if last == Some(today) || (weekdays && matches!(today.weekday(), Weekday::Sat | Weekday::Sun)) {
        return false;
    }
    let Some(set) = today.and_time(at).and_local_timezone(Local).earliest() else { return false };
    now >= set && now - set < WINDOW
}

/// The routines (by name) whose trigger fires now, and why, in words. `network` and `apps` are
/// what the Mac reports now; `seen` holds what it reported last time (the first look only learns).
fn fired(routines: &[(String, Trigger)], network: Option<String>, apps: Option<HashSet<String>>, now: DateTime<Local>, seen: &mut Seen) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (name, trigger) in routines {
        match trigger {
            Trigger::Daily { at, weekdays } => {
                if time_due(*at, *weekdays, seen.started.get(&id_of(name)).copied(), now) {
                    seen.started.insert(id_of(name), now.date_naive());
                    out.push((name.clone(), format!("it's {}", at.format("%-I:%M %p"))));
                }
            }
            Trigger::Network { id, label } => {
                let joined = matches!(&seen.network, Some(before) if before.as_deref() != Some(id.as_str())) && network.as_deref() == Some(id.as_str());
                if joined {
                    out.push((name.clone(), if label == "home" { "you're home".into() } else { "you joined that network".into() }));
                }
            }
            Trigger::App(app) => {
                let is_open = |set: &HashSet<String>| set.iter().any(|a| a.eq_ignore_ascii_case(app));
                if let (Some(before), Some(now_open)) = (&seen.apps, &apps) {
                    if !is_open(before) && is_open(now_open) {
                        out.push((name.clone(), format!("{app} opened")));
                    }
                }
            }
        }
    }
    if network.is_some() || seen.network.is_none() {
        seen.network = Some(network);
    }
    if apps.is_some() {
        seen.apps = apps;
    }
    out
}

async fn look(app: &AppHandle) -> Vec<Notice> {
    let state = app.state::<AppState>();
    let keeper = state.settings().active_keeper.clone();
    let cached = SEEN.lock().ok().and_then(|s| s.routines.clone()).filter(|(at, _)| at.elapsed() < FRESH).map(|(_, r)| r);
    let routines = match cached {
        Some(r) => r,
        None => {
            let Ok(profile) = state.keeper_or_active(&keeper) else { return Vec::new() };
            let Ok(memory) = state.memory_for(&profile) else { return Vec::new() };
            let Ok(list) = memory.routines().await else { return Vec::new() };
            let read: Vec<(String, Trigger)> = list.into_iter().filter_map(|r| Some((r.name, Trigger::parse(r.trigger.as_deref()?)?))).collect();
            if let Ok(mut seen) = SEEN.lock() {
                seen.routines = Some((std::time::Instant::now(), read.clone()));
            }
            read
        }
    };
    if routines.is_empty() {
        return Vec::new();
    }
    // Only what a trigger needs is read: the network or the open apps.
    let network = if routines.iter().any(|(_, t)| matches!(t, Trigger::Network { .. })) { crate::platform::network_fingerprint().await } else { None };
    let apps = if routines.iter().any(|(_, t)| matches!(t, Trigger::App(_))) { crate::platform::open_apps().await.ok().map(|a| a.into_iter().collect()) } else { None };
    let Ok(mut seen) = SEEN.lock() else { return Vec::new() };
    for (name, why) in fired(&routines, network, apps, Local::now(), &mut seen) {
        eprintln!("[watch] a routine's trigger fired");
        let _ = app.emit(events::ROUTINE_DUE, json!({ "keeper": keeper, "name": name, "why": why }));
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, h: u32, m: u32) -> DateTime<Local> {
        // 2026-11-30 is a Monday.
        Local.with_ymd_and_hms(2026, 11, day, h, m, 0).unwrap()
    }

    #[test]
    fn the_words_that_set_a_trigger() {
        assert_eq!(trigger_words("run my garden check every day at 7am"), Some(json!({ "name": "garden check", "when": "daily", "at": "07:00" })));
        assert_eq!(trigger_words("Run my Friday tidy every weekday at 5:30 pm."), Some(json!({ "name": "Friday tidy", "when": "weekdays", "at": "17:30" })));
        assert_eq!(trigger_words("do the backup routine at 9 every evening"), Some(json!({ "name": "backup", "when": "daily", "at": "21:00" })));
        assert_eq!(trigger_words("run my evening routine when I get home"), Some(json!({ "name": "evening", "when": "home" })));
        assert_eq!(trigger_words("run my sync whenever I join this wifi"), Some(json!({ "name": "sync", "when": "network" })));
        assert_eq!(trigger_words("run my focus setup when I open Xcode"), Some(json!({ "name": "focus setup", "when": "app", "app": "Xcode" })));
        assert_eq!(trigger_words("start my music routine whenever Spotify opens"), Some(json!({ "name": "music", "when": "app", "app": "Spotify" })));
        assert_eq!(trigger_words("stop running my garden check by itself"), Some(json!({ "name": "garden check", "when": "off" })));
        assert_eq!(trigger_words("run my Friday tidy"), None, "running now is the routine's expansion, not a trigger");
        assert_eq!(trigger_words("run the tests when I open a pull request"), Some(json!({ "name": "tests", "when": "app", "app": "a pull request" })), "set only if a routine of that name exists (said otherwise)");
    }

    #[test]
    fn a_time_said_as_people_say_it() {
        assert_eq!(clock("7am"), NaiveTime::from_hms_opt(7, 0, 0));
        assert_eq!(clock("7:30 p.m."), NaiveTime::from_hms_opt(19, 30, 0));
        assert_eq!(clock("12 am"), NaiveTime::from_hms_opt(0, 0, 0));
        assert_eq!(clock("19:00"), NaiveTime::from_hms_opt(19, 0, 0));
        assert_eq!(clock("noon"), NaiveTime::from_hms_opt(12, 0, 0));
        assert_eq!(clock("13pm"), None);
        assert_eq!(clock("25:00"), None);
    }

    #[test]
    fn a_trigger_is_kept_and_read_back_the_same() {
        for t in [Trigger::Daily { at: NaiveTime::from_hms_opt(7, 30, 0).unwrap(), weekdays: true }, Trigger::Network { id: "a1b2c3d4e5f6".into(), label: "home".into() }, Trigger::App("Final Cut Pro".into())] {
            assert_eq!(Trigger::parse(&t.text()), Some(t.clone()), "{}", t.text());
        }
        assert_eq!(Trigger::parse("moon 3"), None);
        assert_eq!(Trigger::Daily { at: NaiveTime::from_hms_opt(17, 30, 0).unwrap(), weekdays: true }.words(), "every weekday at 5:30 PM");
    }

    #[test]
    fn a_timed_routine_starts_once_on_its_days_and_never_late() {
        let seven = NaiveTime::from_hms_opt(7, 0, 0).unwrap();
        assert!(time_due(seven, false, None, at(30, 7, 0)));
        assert!(time_due(seven, false, None, at(30, 7, 9)));
        assert!(!time_due(seven, false, None, at(30, 7, 11)), "the Mac slept through it: skipped, a routine acts");
        assert!(!time_due(seven, false, Some(at(30, 7, 0).date_naive()), at(30, 7, 1)), "once a day");
        assert!(!time_due(seven, true, None, at(29, 7, 1)), "Sunday is not a weekday");
        assert!(time_due(seven, true, None, at(30, 7, 1)), "Monday is");
    }

    #[test]
    fn joining_a_network_or_opening_an_app_fires_on_the_change_only() {
        let routines = vec![("evening".to_string(), Trigger::Network { id: "home1".into(), label: "home".into() }), ("focus".to_string(), Trigger::App("Xcode".into()))];
        let mut seen = Seen::default();
        let apps = |names: &[&str]| Some(names.iter().map(|n| n.to_string()).collect::<HashSet<_>>());
        assert!(fired(&routines, Some("home1".into()), apps(&["Xcode"]), at(30, 18, 0), &mut seen).is_empty(), "the first look only learns: already home, already open");
        assert!(fired(&routines, Some("home1".into()), apps(&["Xcode"]), at(30, 18, 1), &mut seen).is_empty(), "nothing changed");
        assert!(fired(&routines, Some("cafe".into()), apps(&[]), at(30, 18, 2), &mut seen).is_empty(), "left home, quit Xcode");
        let back = fired(&routines, Some("home1".into()), apps(&["xcode"]), at(30, 18, 3), &mut seen);
        assert_eq!(back, vec![("evening".to_string(), "you're home".to_string()), ("focus".to_string(), "Xcode opened".to_string())]);
        assert!(fired(&routines, None, None, at(30, 18, 4), &mut seen).is_empty(), "a look that could not read keeps what it knew");
        assert!(fired(&routines, Some("home1".into()), apps(&["Xcode"]), at(30, 18, 5), &mut seen).is_empty(), "still home: not again");
    }
}
