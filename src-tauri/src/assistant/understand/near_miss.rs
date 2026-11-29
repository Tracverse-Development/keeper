//! Near misses: the same request with the words around it ("hey, can you … for me?"), a
//! contraction written without its apostrophe ("whats"), a sum said in words ("17 times 23"),
//! or one slip of the keys ("wether"). The
//! corrected words are asked again of the whole phrasings (`super::one`), never run on their own:
//! a correction that does not make a whole phrasing is not used.

use std::sync::OnceLock;

use regex::Regex;

use crate::sdk::instant;

/// Openings and closings around a request that change nothing about it.
const OPENING: &str = r"(?i)^(?:(?:hey|hi|hello|ok|okay|so|um+|uh+|well|yo|right)[,!.]?\s+)*(?:(?:can|could|would|will) you(?: please)?(?: just)?\s+|please\s+|i (?:want|need|would like|'d like) (?:you )?to\s+|go ahead and\s+|(?:just|quickly)\s+)*(?:tell me\s+((?:what|when|where|how|which|who)(?:'?s)?)\b)?";
/// An operation said in words, between two numbers ("17 times 23", "100 divided by 4").
const SAID_OPERATION: &str = r"(?i)(\d)\s+(times|multiplied by|plus|minus|divided by|over)\s+(-?\d)";
const CLOSING: &str = r"(?i)[,\s]+(?:for me|please|right now|real quick|thanks|thank you|now)\s*([.!?]*)$";

/// Contractions often typed without the apostrophe.
const CONTRACTIONS: [(&str, &str); 11] = [("whats", "what's"), ("wheres", "where's"), ("hows", "how's"), ("whos", "who's"), ("im", "i'm"), ("dont", "don't"), ("cant", "can't"), ("theres", "there's"), ("isnt", "isn't"), ("its", "it's"), ("thats", "that's")];

/// The words the phrasings are made of, for typo repair (a word is changed only into one of these).
const VOCABULARY: &[&str] = &[
    "weather", "forecast", "tomorrow", "yesterday", "tonight", "reminder", "reminders", "remind", "calendar", "schedule", "battery", "volume", "brightness",
    "screenshot", "clipboard", "downloads", "documents", "desktop", "pictures", "folder", "routine", "routines", "snooze", "minutes", "focus", "pomodoro",
    "directions", "search", "google", "morning", "evening", "brief", "music", "playing", "video", "videos", "youtube", "settings", "bluetooth", "dictionary",
    "define", "convert", "calculate", "shortcut", "shortcuts", "screen", "awake", "space", "network", "contacts", "email", "inbox", "unread", "recent",
    "working", "files", "pause", "previous", "weekend", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "upcoming",
];

/// The words with what is not part of the request taken out and slips mended, or None when
/// nothing changed (the words were already as good as they get).
pub fn corrected(said: &str) -> Option<String> {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    static CLOSE: OnceLock<Regex> = OnceLock::new();
    let mut words = said.trim().to_string();
    // The opening, keeping a question word that "tell me" introduced ("tell me what time it is").
    words = instant::pattern(&OPEN, OPENING).replace(&words, "$1").trim().to_string();
    for _ in 0..2 {
        words = instant::pattern(&CLOSE, CLOSING).replace(&words, "$1").trim().to_string();
    }
    let mended: Vec<String> = words.split(' ').map(mend).collect();
    let mut words = mended.join(" ");
    static OPERATION: OnceLock<Regex> = OnceLock::new();
    // Twice: "2 plus 3 times 4" overlaps at the 3.
    for _ in 0..2 {
        words = instant::pattern(&OPERATION, SAID_OPERATION)
            .replace_all(&words, |c: &regex::Captures| {
                let sign = match c[2].to_lowercase().as_str() {
                    "times" | "multiplied by" => "*",
                    "plus" => "+",
                    "minus" => "-",
                    _ => "/",
                };
                format!("{} {sign} {}", &c[1], &c[3])
            })
            .into_owned();
    }
    (!words.is_empty() && words != said.trim()).then_some(words)
}

/// One word, with its contraction or slip mended (punctuation around it kept).
fn mend(word: &str) -> String {
    let core = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
    let start = word.find(core).unwrap_or(0);
    let (before, after) = (&word[..start], &word[start + core.len()..]);
    let lower = core.to_lowercase();
    if let Some((_, fixed)) = CONTRACTIONS.iter().find(|(bare, _)| *bare == lower) {
        return format!("{before}{fixed}{after}");
    }
    if lower.chars().count() < 5 || VOCABULARY.contains(&lower.as_str()) || !lower.chars().all(char::is_alphabetic) {
        return word.to_string();
    }
    let allowed = if lower.chars().count() >= 8 { 2 } else { 1 };
    let mut close: Vec<(&str, usize)> = VOCABULARY.iter().map(|v| (*v, distance(&lower, v))).filter(|(_, d)| *d <= allowed).collect();
    close.sort_by_key(|(_, d)| *d);
    match close.as_slice() {
        // Only one word that near: two equally near ones is a guess.
        [(best, d), rest @ ..] if rest.first().is_none_or(|(_, d2)| d2 > d) => format!("{before}{best}{after}"),
        _ => word.to_string(),
    }
}

/// Edits between two words (insert, delete, replace, or swap two neighbours).
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        d[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_around_a_request_come_off() {
        assert_eq!(corrected("Hey, can you please open my documents for me?").as_deref(), Some("open my documents?"));
        assert_eq!(corrected("could you tell me what time it is in Tokyo").as_deref(), Some("what time it is in Tokyo"));
        assert_eq!(corrected("I want you to brief me now").as_deref(), Some("brief me"));
        assert_eq!(corrected("hey, can you tell me whats my battery for me?").as_deref(), Some("what's my battery?"), "found in the test Mac");
        assert_eq!(corrected("open my documents"), None, "nothing to change");
    }

    #[test]
    fn a_sum_said_in_words_is_written_as_one() {
        assert_eq!(corrected("What's 17 times 23?").as_deref(), Some("What's 17 * 23?"));
        assert_eq!(corrected("what is 2 plus 3 times 4").as_deref(), Some("what is 2 + 3 * 4"));
        assert_eq!(corrected("what's 100 divided by 4").as_deref(), Some("what's 100 / 4"));
        assert_eq!(corrected("remind me 3 times a day"), None, "not between two numbers");
    }

    #[test]
    fn contractions_and_one_slip_are_mended() {
        assert_eq!(corrected("whats my battery").as_deref(), Some("what's my battery"));
        assert_eq!(corrected("whats the wether in Tokyo").as_deref(), Some("what's the weather in Tokyo"));
        assert_eq!(corrected("show my donwloads folder").as_deref(), Some("show my downloads folder"));
        assert_eq!(corrected("what's the weather in Paris").as_deref(), None, "a name is never mended");
        assert_eq!(distance("wether", "weather"), 1);
        assert_eq!(distance("donwloads", "downloads"), 1, "two letters swapped");
    }
}
