//! A follow-up on the last answer, in a few words: "and tomorrow?", "what about next week?",
//! "how about in London?". The last ask's words (or input) are changed in that one place and asked
//! again, so a follow-up runs only what a whole phrasing would.

use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

use super::Last;
use crate::sdk::instant;

/// What the follow-up becomes: new words to ask, or the last ability with a changed input.
#[derive(Debug, PartialEq)]
pub enum Follow {
    Said(String),
    Input(String, Value),
}

const OPENING: &str = r"(?i)^(?:ok(?:ay)?,?\s+)?(?:and|what about|how about|and what about|and how about)\s+(.{2,40}?)\s*\??$";
/// A day or span, said alone ("tomorrow", "next week", "on Friday", "this weekend").
const WHEN: &str = r"(?i)^(today|tonight|tomorrow|this week|next week|this weekend|next weekend|(?:on\s+|this\s+|next\s+)?(?:mon|tues|wednes|thurs|fri|satur|sun)day)$";
/// The same, inside the last ask's words.
const WHEN_INSIDE: &str = r"(?i)\b(today|tonight|tomorrow|this week|next week|this weekend|next weekend|(?:on\s+|this\s+|next\s+)?(?:mon|tues|wednes|thurs|fri|satur|sun)day)\b";

/// Asks whose input takes a place directly.
const BY_PLACE: [&str; 2] = ["weather", "map"];

/// The follow-up the words make of `last`, or None (not a follow-up, or nothing to change).
pub fn follow(said: &str, last: &Last) -> Option<Follow> {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    static TIME: OnceLock<Regex> = OnceLock::new();
    static INSIDE: OnceLock<Regex> = OnceLock::new();
    let rest = instant::pattern(&OPEN, OPENING).captures(said.trim())?.get(1)?.as_str().trim().to_string();
    if instant::pattern(&TIME, WHEN).is_match(&rest) {
        let when = rest.to_lowercase();
        if last.skill == "weather" {
            let mut input = last.input.clone();
            input["when"] = Value::String(when);
            return Some(Follow::Input(last.skill.clone(), input));
        }
        let inside = instant::pattern(&INSIDE, WHEN_INSIDE);
        let words = if inside.is_match(&last.said) { inside.replace(&last.said, when.as_str()).into_owned() } else { format!("{} {when}", instant::clean(&last.said)) };
        return Some(Follow::Said(words));
    }
    // "in London", "for Tokyo", "London": a place, for an ask about a place.
    let place = rest.strip_prefix("in ").or_else(|| rest.strip_prefix("for ")).or_else(|| rest.strip_prefix("at ")).unwrap_or(&rest).trim();
    if place.is_empty() || !place.chars().next().is_some_and(char::is_uppercase) && !rest.starts_with("in ") {
        return None;
    }
    if BY_PLACE.contains(&last.skill.as_str()) {
        let mut input = last.input.clone();
        input["place"] = Value::String(place.to_string());
        return Some(Follow::Input(last.skill.clone(), input));
    }
    (last.skill == "time-in").then(|| Follow::Said(format!("what time is it in {place}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn last(said: &str, skill: &str, input: Value) -> Last {
        Last { said: said.into(), skill: skill.into(), input }
    }

    #[test]
    fn a_day_changes_the_day_of_the_last_ask() {
        let agenda = last("what's on tomorrow", "upcoming", json!({}));
        assert_eq!(follow("and next week?", &agenda), Some(Follow::Said("what's on next week".into())));
        assert_eq!(follow("what about on Friday", &agenda), Some(Follow::Said("what's on on friday".into())));
        let weather = last("what's the weather in Tokyo", "weather", json!({ "place": "Tokyo" }));
        assert_eq!(follow("And tomorrow?", &weather), Some(Follow::Input("weather".into(), json!({ "place": "Tokyo", "when": "tomorrow" }))));
        let files = last("what did I work on today", "recent-work", json!({ "since": "today" }));
        assert_eq!(follow("and yesterday?", &files), None, "yesterday is not a span this knows: the mind");
    }

    #[test]
    fn a_place_changes_the_place_of_an_ask_about_one() {
        let weather = last("what's the weather in Tokyo tomorrow", "weather", json!({ "place": "Tokyo", "when": "tomorrow" }));
        assert_eq!(follow("what about London?", &weather), Some(Follow::Input("weather".into(), json!({ "place": "London", "when": "tomorrow" }))));
        let clock = last("what time is it in Tokyo", "time-in", json!({ "zone": "Asia/Tokyo" }));
        assert_eq!(follow("and in Paris?", &clock), Some(Follow::Said("what time is it in Paris".into())));
        let battery = last("what's my battery", "battery", json!({}));
        assert_eq!(follow("and London?", &battery), None, "the battery has no place");
        assert_eq!(follow("and what do you think about that?", &weather), None, "conversation");
    }
}
