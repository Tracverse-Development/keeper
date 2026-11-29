//! Talking over the keeper (barge-in): while it speaks with "Interrupt by speaking" on, the
//! helper keeps listening through Apple's echo cancellation (`native/voice/mouth.swift`) and
//! sends what it hears. Cancellation is never perfect, so what is heard is checked against what
//! the keeper is saying: only words it is NOT saying are the person.
//!
//! - [`is_the_person`]: stop the keeper? A stop word it is not saying itself ("wait", "stop"),
//!   or at least two of the last few words heard that are not its own and are most of them.
//! - [`own_words`]: the person's sentence, with any of the keeper's words heard before it taken off.
//! - [`echo`]: a whole sentence heard while (or just after) it spoke that is only its own words.

use std::collections::HashSet;

/// Words that stop the keeper on their own.
const STOPS: [&str; 10] = ["stop", "wait", "hold on", "hang on", "quiet", "shush", "enough", "pause", "never mind", "excuse me"];
/// How many of the newest words heard are weighed (a partial holds everything since it began).
const TAIL: usize = 6;
/// New words needed to stop the keeper.
const NEW_WORDS: usize = 2;

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

fn has_phrase(words: &[String], phrase: &str) -> bool {
    let p: Vec<&str> = phrase.split(' ').collect();
    words.windows(p.len()).any(|w| w.iter().zip(&p).all(|(a, b)| a == b))
}

/// Whether `heard` (while the keeper says `saying`) is the person talking over it.
pub fn is_the_person(heard: &str, saying: &str) -> bool {
    let heard = words(heard);
    let said = words(saying);
    if STOPS.iter().any(|s| has_phrase(&heard, s) && !has_phrase(&said, s)) {
        return true;
    }
    let own: HashSet<&String> = said.iter().collect();
    let tail = &heard[heard.len().saturating_sub(TAIL)..];
    let new = tail.iter().filter(|w| !own.contains(w)).count();
    new >= NEW_WORDS && new * 2 > tail.len()
}

/// The person's sentence: `heard` with the keeper's own words before the first new one removed.
pub fn own_words(heard: &str, saying: &str) -> String {
    let own: HashSet<String> = words(saying).into_iter().collect();
    let parts: Vec<&str> = heard.split_whitespace().collect();
    let first_new = parts.iter().position(|p| words(p).iter().any(|w| !own.contains(w))).unwrap_or(parts.len());
    parts[first_new..].join(" ")
}

/// A sentence that is only the keeper's own words (its voice, heard back): never a command.
pub fn echo(heard: &str, saying: &str) -> bool {
    !saying.trim().is_empty() && own_words(heard, saying).trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAYING: &str = "A rainbow forms when sunlight enters raindrops and bends.";

    #[test]
    fn its_own_voice_heard_back_never_stops_it() {
        assert!(!is_the_person("a rainbow forms when sunlight", SAYING));
        assert!(!is_the_person("rainbow forms when sun light enters", SAYING), "one word heard wrong is not the person");
        assert!(!is_the_person("", SAYING));
        assert!(echo("A rainbow forms when", SAYING));
    }

    #[test]
    fn the_person_talking_over_it_does() {
        assert!(is_the_person("wait", SAYING));
        assert!(is_the_person("a rainbow forms when hold on", SAYING));
        assert!(is_the_person("a rainbow forms when what about tomorrow's weather", SAYING));
        assert!(!is_the_person("stop", "Press stop when you're done."), "a stop word it is saying itself");
        assert!(!echo("what about tomorrow", SAYING));
    }

    #[test]
    fn the_persons_sentence_keeps_only_their_words() {
        assert_eq!(own_words("a rainbow forms what about tomorrow's weather", SAYING), "what about tomorrow's weather");
        assert_eq!(own_words("wait, stop", SAYING), "wait, stop");
        assert_eq!(own_words("rainbow forms", SAYING), "");
    }
}
