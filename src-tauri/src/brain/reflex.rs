//! Umoja's built-in mind: no model, no network. It is conversation and memory only: it learns
//! plain statements about the person, answers from the DKG facts it was handed, forgets on
//! request, greets, tells the time here and says what it can do. Each rule is one function (a
//! Chain of Responsibility: the first rule that recognises the words answers), so a new rule is
//! one new function.
//!
//! Things a keeper DOES (a reminder, opening an app, dark mode, a video, the time in Tokyo) are
//! never rules here: they are SDK abilities whose own phrasings run them before any mind is
//! asked (`sdk::instant`, `Instant::Also`), so there is one implementation for every mind
//! (FIX-0053; a test keeps this list free of them).

use std::sync::OnceLock;

use regex::Regex;
use serde_json::json;

use super::context::{Context, Learned, Thought};
use crate::memory::Fact;
use crate::sdk::instant::{clean, to_second_person};
use crate::sdk::ActionRequest;

type Rule = fn(&str, &Context) -> Option<Thought>;

/// Every rule by name, in the order they are tried.
const RULES: &[(&str, Rule)] = &[
    ("memory_question", memory_question),
    ("forget", forget),
    ("my_name_is", my_name_is),
    ("remember_that", remember_that),
    ("statement", statement),
    ("recall_all", recall_all),
    ("recall_actions", recall_actions),
    ("ask_name", ask_name),
    ("who_are_you", who_are_you),
    ("thanks", thanks),
    ("time_now", time_now),
    ("greeting", greeting),
    ("help", help),
    ("question_about_me", question_about_me),
];

/// The built-in mind's answer to what was said (a rule's, or the fallback).
pub fn think(ctx: &Context) -> Thought {
    // "Hi Nova! My name is Sam.": the words without the greeting and the keeper's name (FIX-0068).
    let said = crate::sdk::instant::addressed(&ctx.said, &ctx.assistant_name);
    RULES.iter().find_map(|(_, rule)| rule(said, ctx)).unwrap_or_else(|| fallback(ctx))
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("rule pattern compiles"))
}

fn reply(text: impl Into<String>) -> Thought {
    Thought { reply: text.into(), ..Thought::default() }
}

fn learned(text: String, category: &str) -> Thought {
    let reply_text = format!("Got it. I'll remember that {}.", lower_first(&text));
    Thought { reply: reply_text, remember: vec![Learned { text, category: category.into(), about: vec![] }], ..Thought::default() }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Words that end a name: "My name is Amos and I love cricket" is Amos (and the rest is heard too).
const AFTER_A_NAME: &[&str] = &["and", "but", "so", "or", "&", "because", "who", "i", "i'm", "from"];
/// The most words a name is taken to have.
const NAME_WORDS: usize = 4;

/// "My name is Amos", "call me Ada": the name is learned, and what follows it ("and I love
/// cricket") is learned too when it is a statement the `statement` rule understands. The name
/// stops at punctuation or a joining word (FIX-0053: "Amos and I love cricket" was the name).
fn my_name_is(said: &str, ctx: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    let caps = re(&R, r"(?i)^(?:hi|hello|hey)?[, ]*(?:my name is|my name's|call me|i am called|i'm called)\s+(\p{L}.*)$").captures(said)?;
    let (name, rest) = split_name(&caps[1]);
    if name.is_empty() {
        return None;
    }
    let mut t = learned(format!("Your name is {name}"), "identity");
    t.reply = format!("Lovely to meet you, {name}. I'll remember that.");
    if let Some(more) = statement(&rest, ctx) {
        let also: Vec<String> = more.remember.iter().map(|l| lower_first(&l.text)).collect();
        t.reply = format!("Lovely to meet you, {name}. I'll remember your name, and that {}.", join_naturally(&also));
        t.remember.extend(more.remember);
    }
    Some(t)
}

/// "Amos and I love cricket" → ("Amos", "I love cricket"); "Mary Jane." → ("Mary Jane", "").
fn split_name(words: &str) -> (String, String) {
    let (head, after_mark) = match words.find([',', '.', '!', '?', ';']) {
        Some(at) => (&words[..at], words[at + 1..].trim_start_matches([',', '.', '!', '?', ';', ' '])),
        None => (words, ""),
    };
    let all: Vec<&str> = head.split_whitespace().collect();
    let stop = all.iter().position(|w| AFTER_A_NAME.contains(&w.to_lowercase().as_str())).unwrap_or(all.len());
    let name: Vec<&str> = all[..stop].iter().take(NAME_WORDS).copied().filter(|w| w.chars().all(|c| c.is_alphabetic() || "'-".contains(c))).collect();
    // A joining word is dropped ("and I love cricket" → "I love cricket"); "I" starts the statement.
    let rest_words = match all.get(stop) {
        Some(w) if w.eq_ignore_ascii_case("i") || w.eq_ignore_ascii_case("i'm") => &all[stop..],
        Some(_) => &all[stop + 1..],
        None => &all[all.len()..],
    };
    let rest = [rest_words.join(" "), after_mark.to_string()].into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join(". ");
    (clean(&name.join(" ")), rest.trim().to_string())
}

fn remember_that(said: &str, _: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    let caps = re(&R, r"(?i)^(?:please\s+)?(?:remember|note|don't forget)(?:\s+that)?[:,]?\s+(.{3,})").captures(said)?;
    Some(learned(to_second_person(&clean(&caps[1])), "general"))
}

/// Plain statements about the person: "I like…", "My favourite… is…", "I live in…", "I work at…".
/// Two joined by "and" are two facts, each found on its own (FIX-0069: "I love gardening and my
/// dog is called Biscuit" was one fact, so "what's my dog called?" read back the gardening too).
fn statement(said: &str, ctx: &Context) -> Option<Thought> {
    let parts = joined_statements(said);
    if parts.len() > 1 {
        let each: Option<Vec<Thought>> = parts.iter().map(|p| one_statement(p, ctx)).collect();
        if let Some(each) = each {
            let remember: Vec<Learned> = each.into_iter().flat_map(|t| t.remember).collect();
            let said_back: Vec<String> = remember.iter().map(|l| lower_first(&l.text)).collect();
            return Some(Thought { reply: format!("Got it. I'll remember that {}.", said_back.join(", and that ")), remember, ..Thought::default() });
        }
    }
    one_statement(said, ctx)
}

/// "I love gardening and my dog is called Biscuit" → ["I love gardening", "my dog is called
/// Biscuit"]: split only where "and" starts a new statement about the person ("I", "my", "I'm").
fn joined_statements(said: &str) -> Vec<&str> {
    let lower = said.to_lowercase();
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, _) in lower.match_indices(" and ") {
        let next = &lower[at + 5..];
        if ["i ", "my ", "i'm "].iter().any(|w| next.starts_with(w)) {
            parts.push(said[start..at].trim_end_matches([',', ' ']));
            start = at + 5;
        }
    }
    parts.push(&said[start..]);
    parts
}

fn one_statement(said: &str, _: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = re(&R, r"(?i)^(?:i (?:really )?(like|love|prefer|enjoy|hate|dislike|live|work|study|was born)|my (favou?rite|birthday|wife|husband|son|daughter|sister|brother|mother|mom|mum|father|dad|friend|church|job|email|phone|address|dog|cat)|i'm (?:a|an|from|allergic))\b.{2,}");
    let caps = r.captures(said)?;
    let key = caps.get(1).or(caps.get(2)).map(|m| m.as_str().to_lowercase()).unwrap_or_default();
    let category = match key.as_str() {
        "like" | "love" | "prefer" | "enjoy" | "hate" | "dislike" | "favourite" | "favorite" => "preference",
        "live" | "address" => "place",
        "work" | "study" | "job" => "work",
        "birthday" | "was born" => "identity",
        "wife" | "husband" | "son" | "daughter" | "sister" | "brother" | "mother" | "mom" | "mum" | "father" | "dad" | "friend" | "dog" | "cat" => "person",
        _ => "general",
    };
    let category = if said.to_lowercase().contains("allergic") { "health" } else { category };
    Some(learned(to_second_person(&clean(said)), category))
}

/// "What did you do today?", "what did we talk about this week?", "what didn't work?": catalog questions.
fn memory_question(said: &str, _: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    let caps = re(&R, r"(?i)^what (?:did|have) (?:you|we) (do|done|talk(?:ed)? about|run|ran)(?: for me)?\s*(today|yesterday|this week|this month|lately|recently)?\??$").captures(said);
    if let Some(c) = caps {
        let days = match c.get(2).map(|m| m.as_str().to_lowercase()).as_deref() {
            Some("today") => 1,
            Some("yesterday") => 2,
            Some("this month") => 31,
            _ => 7,
        };
        let question = if c[1].to_lowercase().starts_with("talk") { "turns-recent" } else { "actions-recent" };
        return Some(action("ask-memory", json!({ "question": question, "days": days.to_string() })));
    }
    let lower = said.to_lowercase();
    let question = if lower.contains("didn't work") || lower.contains("what failed") {
        "actions-failed"
    } else if lower.contains("what did you run") || lower.contains("commands you ran") {
        "agent-steps"
    } else if lower.contains("how much do you know") || lower.contains("how big is your memory") {
        "memory-size"
    } else {
        return None;
    };
    Some(action("ask-memory", json!({ "question": question })))
}

fn forget(said: &str, _: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    let caps = re(&R, r"(?i)^(?:please\s+)?forget(?:\s+that|\s+about)?\s+(.{3,})").captures(said)?;
    let what = clean(&caps[1]);
    Some(Thought { reply: String::new(), forget: vec![to_second_person(&what)], ..Thought::default() })
}

fn action(skill: &str, input: serde_json::Value) -> Thought {
    Thought { actions: vec![ActionRequest { skill: skill.into(), input }], ..Thought::default() }
}

fn recall_all(said: &str, ctx: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)(what do you (?:know|remember) about me|what have you learned|what's in (?:your|my) memory|tell me about myself)").find(said)?;
    if ctx.facts.is_empty() {
        return Some(reply("I don't know anything about you yet. Tell me about yourself and I'll remember it."));
    }
    let list: Vec<String> = ctx.facts.iter().take(6).map(|f| lower_first(&f.text)).collect();
    Some(reply(format!("Here's what I know about you: {}.", join_naturally(&list))))
}

fn recall_actions(said: &str, _: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)(what (?:have|did) you (?:done|do)|what did you do for me|your history|show (?:me )?your actions)").find(said)?;
    Some(action("recall-actions", json!({})))
}

fn ask_name(said: &str, ctx: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)(what(?:'s| is) my name|who am i|do you know my name)").find(said)?;
    Some(match identity(&ctx.facts, "Your name is ") {
        Some(name) => reply(format!("You're {name}.")),
        None => reply("I don't know your name yet. Tell me, and I'll remember it."),
    })
}

/// "Who are you?": the keeper says who it is, not what it cannot do (FIX-0068).
fn who_are_you(said: &str, ctx: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)^(?:who are you|what(?:'s| is) your name|who am i talking to)\s*[?.!]*$").find(said)?;
    Some(reply(format!("I'm {}, your keeper. I remember what you tell me on your own memory node, and I do quick things on this Mac. Ask \"what can you do?\" to hear them.", ctx.assistant_name)))
}

/// "Thanks!": a plain answer, not the list of what the built-in mind can do (FIX-0068).
fn thanks(said: &str, _: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)^(?:thanks|thank you|thx|ty|cheers)(?: (?:so much|a lot|very much|again))?(?: \p{L}+)?\s*[!.]*$").find(said)?;
    Some(reply("You're welcome."))
}

/// The time HERE. "What time is it in Tokyo?" is the `time-in` ability's (its phrasings run it
/// first); a place it does not know is not answered with the local time (FIX-0053).
fn time_now(said: &str, ctx: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)(what time is it|what's the time|the time\??$|what(?:'s| is) (?:the date|today)|what day is it)").find(said)?;
    if said.to_lowercase().contains(" in ") {
        return None;
    }
    Some(reply(format!("It's {}.", ctx.now_local)))
}

fn greeting(said: &str, ctx: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)^(hi|hello|hey|good (?:morning|afternoon|evening)|yo)\b[ ,!.]*(?:umoja|there)?[ !.]*$").find(said)?;
    Some(reply(match identity(&ctx.facts, "Your name is ") {
        Some(name) => format!("Hello {name}. What can I do for you?"),
        None => format!("Hello, I'm {}. What should I call you?", ctx.assistant_name),
    }))
}

fn help(said: &str, _: &Context) -> Option<Thought> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)(what can you do|help me|how do you work|what are you)").find(said)?;
    Some(reply(WITHOUT_AN_AI))
}

/// What works with no AI connected, said truthfully: memory, and the abilities whose own words
/// run them (`sdk::instant`; which ones depends on the mode, System Administrator has them all).
const WITHOUT_AN_AI: &str = "I'm using my built-in mind, so I work without an AI. Tell me about yourself and I'll remember it on your own memory node and recall it later. \
I can also do quick things at once: set a reminder (\"remind me in 10 minutes to stretch\"), open an app or a website, show you a video (\"show me a video on how to tie a tie\"), \
tell the time here or in another city, work out a sum or a conversion, turn dark mode on, take a screenshot, and check that everything is working. \
For open conversation, connect an AI in Settings.";

/// A question about the person ("what's my favourite drink?") answered from the recalled facts.
fn question_about_me(said: &str, ctx: &Context) -> Option<Thought> {
    let lower = said.to_lowercase();
    let is_question = lower.ends_with('?') || ["what", "who", "where", "when", "which", "do i", "am i", "how old"].iter().any(|w| lower.starts_with(w));
    if !is_question || !(lower.contains(" my ") || lower.contains(" i ") || lower.starts_with("do i") || lower.starts_with("am i")) {
        return None;
    }
    let asked: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 4).collect();
    let best = ctx.facts.iter().find(|f| {
        let t = f.text.to_lowercase();
        asked.iter().any(|w| t.contains(w))
    });
    match best {
        Some(fact) => Some(reply(format!("You told me {}.", lower_first(&fact.text)))),
        // "Where do I live?" with nothing known: say so, not the list of what it can do (FIX-0068).
        None if about_the_person(&lower) => Some(reply("I don't know that yet. Tell me, and I'll remember it.")),
        None => None,
    }
}

fn fallback(ctx: &Context) -> Thought {
    // "Remind me to call Maya at 5" needs am or pm; the remind ability's words take a clear time.
    if said_starts(&ctx.said, "remind me") {
        return reply("Tell me when, and I'll set it: \"remind me to call Maya at 5 pm\" or \"remind me in 10 minutes to stretch\".");
    }
    reply(format!(
        "I'm using my built-in mind right now, so I can remember what you tell me about yourself and recall it, and do quick things: reminders, opening apps and websites, videos, the time anywhere, sums, and your Mac's settings. For open conversation, connect an AI in Settings. {} is listening.",
        ctx.assistant_name
    ))
}

fn said_starts(said: &str, words: &str) -> bool {
    said.trim().to_lowercase().starts_with(words)
}

/// A question about the person themselves (where they live, what they like, their family),
/// as opposed to their computer ("what's my IP address?"), which the built-in mind cannot answer.
fn about_the_person(lower: &str) -> bool {
    const ABOUT: &[&str] = &["do i live", "favourite", "favorite", "birthday", "how old am i", "do i like", "do i love", "do i work", "my job", "my wife", "my husband", "my partner", "my sister", "my brother", "my mum", "my mom", "my dad", "my son", "my daughter", "my dog", "my cat", "am i from"];
    ABOUT.iter().any(|w| lower.contains(w))
}

fn identity(facts: &[Fact], prefix: &str) -> Option<String> {
    facts.iter().find_map(|f| f.text.strip_prefix(prefix).map(str::to_string))
}

fn join_naturally(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
#[path = "reflex_tests.rs"]
mod tests;
