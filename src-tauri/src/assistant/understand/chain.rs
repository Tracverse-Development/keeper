//! A chain of asks in one sentence: "what's my battery and turn on dark mode", "add the seed swap
//! to my calendar tomorrow at 10am and remind me an hour before". Every part must be an instant
//! ask (`super::one`) or the whole sentence goes to the mind, which can do several things at once:
//! a chain is never half done. "Remind me an hour before" is read against the event the part
//! before it puts on the calendar.

use std::sync::OnceLock;

use chrono::{Local, NaiveDateTime};
use regex::Regex;
use serde_json::json;

use super::{one, request, Ask};
use crate::keepers::kit::roles::Role;
use crate::sdk::instant;

/// The most parts a chain may have (`assistant::turn` runs at most four actions).
pub const MOST: usize = 3;

const JOINS: &str = r"(?i)\s*,?\s+(?:and then|and also|then|and)\s+|\s*;\s*";
/// "remind me an hour before", "remind me 30 minutes before it".
const BEFORE: &str = r"(?i)^(?:please\s+)?(?:also\s+)?remind me\s+(an?|half an|\d{1,3})\s*(hours?|hrs?|minutes?|mins?)\s+before(?:\s+(?:it|that|then))?\s*[.!]?$";

/// The asks of a chain, or None when the sentence is one ask or any part is for the mind.
pub fn asks(said: &str, mode: &Role) -> Option<Vec<Ask>> {
    static J: OnceLock<Regex> = OnceLock::new();
    let parts: Vec<&str> = instant::pattern(&J, JOINS).split(said.trim()).map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.len() < 2 || parts.len() > MOST {
        return None;
    }
    let mut out: Vec<Ask> = Vec::new();
    for part in parts {
        let ask = before(part, out.last(), mode).or_else(|| one(part, mode))?;
        out.push(ask);
    }
    Some(out)
}

/// "Remind me an hour before", after a part that adds an event: a reminder that long before it.
fn before(part: &str, previous: Option<&Ask>, mode: &Role) -> Option<Ask> {
    static B: OnceLock<Regex> = OnceLock::new();
    let c = instant::pattern(&B, BEFORE).captures(part)?;
    let (ability, event) = previous?;
    if ability.id != "add-event" {
        return None;
    }
    let ahead = match c[1].to_lowercase().as_str() {
        "half an" => 30 * 60,
        amount => instant::seconds_in(amount, &c[2])?,
    };
    let start = NaiveDateTime::parse_from_str(event["start"].as_str()?, "%Y-%m-%dT%H:%M").ok()?.and_local_timezone(Local).earliest()?;
    // A second over, so the reminder lands on the minute and not just before it ("1:29" for 1:30:
    // the test Mac).
    let seconds = (start - Local::now()).num_seconds() - ahead + 1;
    if seconds <= 0 {
        return None;
    }
    let title = event["title"].as_str()?;
    request("remind", json!({ "text": format!("get ready for {title}"), "inSeconds": seconds }), mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keepers::kit::roles;

    #[test]
    fn remind_me_before_is_read_against_the_event_before_it() {
        let mode = roles::get("assistant");
        let asks = asks("add the seed swap to my calendar tomorrow at 10am and remind me an hour before", &mode).expect("a chain");
        let ids: Vec<_> = asks.iter().map(|(a, _)| a.id).collect();
        assert_eq!(ids, ["add-event", "remind"]);
        assert_eq!(asks[1].1["text"], "get ready for Seed swap");
        let start = chrono::NaiveDateTime::parse_from_str(asks[0].1["start"].as_str().unwrap(), "%Y-%m-%dT%H:%M").unwrap().and_local_timezone(Local).earliest().unwrap();
        let due = Local::now() + chrono::Duration::seconds(asks[1].1["inSeconds"].as_i64().unwrap());
        let early = ((start - chrono::Duration::hours(1)) - due).num_seconds();
        assert!((-2..=0).contains(&early), "an hour before the event, never a minute early ({early} s)");
        assert!(asks_none("remind me an hour before and what's my battery"), "nothing to be before");
    }

    fn asks_none(said: &str) -> bool {
        asks(said, &roles::get("assistant")).is_none()
    }

    #[test]
    fn one_ask_or_any_part_for_the_mind_is_not_a_chain() {
        assert!(asks_none("what's my battery"));
        assert!(asks_none("open my documents and explain recursion"));
        assert!(asks_none("what's my battery and turn on dark mode and mute and lock the screen"), "too many parts");
    }
}
