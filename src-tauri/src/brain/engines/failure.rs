//! What an engine's failure means for the person, in plain words that name the cause and what to
//! do, never the engine's raw message (it can hold paths, request ids, a stack, and it is not
//! addressed to them). One mapping for every engine (FIX-0099 for Claude Code, FIX-0101 for the
//! rest): the turn fails with these words, the built-in mind answers meanwhile, and its note says
//! them. The raw text stays in Keeper's own log, where it can be read to diagnose.
//!
//! Claude Code also ends a failed run with a `"type":"result"` line marked `is_error`, whose text
//! is the CLI's message: `failure_of` reads that line, so it is never taken as the answer.

use serde_json::Value;

/// The plain-words failure on a stream-json `result` line, or None when the line is an answer
/// (or not a result line at all).
pub fn failure_of(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v["type"] != "result" {
        return None;
    }
    let subtype = v["subtype"].as_str().unwrap_or("");
    if !v["is_error"].as_bool().unwrap_or(false) && !subtype.starts_with("error") {
        return None;
    }
    let raw = v["result"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(subtype);
    Some(words("claude", raw))
}

/// A run that failed with only its raw message (stderr, an error event): plain words for the
/// person; the raw text goes to Keeper's own log.
pub fn from_raw(engine: &str, raw: &str) -> String {
    crate::kernel::log::error("mind", &format!("{} failed: {}", label(engine), super::cli::short(raw, 200)));
    words(engine, raw)
}

/// Ollama's local server could not be reached or answered badly (`reqwest` errors carry the URL).
pub fn from_ollama(connect: bool, timeout: bool, raw: &str) -> String {
    crate::kernel::log::error("mind", &format!("Ollama failed: {}", super::cli::short(raw, 200)));
    if connect {
        "Ollama isn't running on this Mac. Open the Ollama app, and I'll use it next time.".into()
    } else if timeout {
        "The model on this Mac took too long to answer. Try again, or pick a smaller model in Settings.".into()
    } else {
        words("ollama", raw)
    }
}

/// An engine's name as the person knows it.
fn label(engine: &str) -> &'static str {
    match engine {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "gemini" => "Gemini",
        "hermes" => "Hermes",
        "ollama" => "Ollama",
        _ => "The engine",
    }
}

/// How to sign an engine in again, in Terminal.
fn sign_in(engine: &str) -> &'static str {
    match engine {
        "claude" => "run `claude` in Terminal, then /login",
        "codex" => "run `codex login` in Terminal",
        "gemini" => "run `gemini` in Terminal and choose how to sign in",
        "hermes" => "run `hermes model` in Terminal",
        _ => "sign in to it again",
    }
}

/// What an engine's failure means for the person, from its own message or stderr. Never the
/// raw text: it can hold paths, request ids or a stack, and it is not addressed to them.
pub fn words(engine: &str, raw: &str) -> String {
    let name = label(engine);
    let said = raw.to_lowercase();
    let any = |marks: &[&str]| marks.iter().any(|m| said.contains(m));
    if any(&["not logged in", "/login", "invalid api key", "oauth", "authentication", "auth method", "error: 401"]) {
        format!("{name} is signed out. Sign in again ({}), and I'll use it next time.", sign_in(engine))
    } else if any(&["usage limit", "rate limit", "rate_limit", "error: 429", "limit reached", "credit balance"]) {
        format!("{name}'s usage limit is reached for now. It resets later; until then I'll answer with the built-in mind.")
    } else if any(&["overloaded", "api error: 5", "internal server error", "api error"]) {
        format!("{name} is busy or having trouble right now. Try again in a minute.")
    } else if any(&["max_turns", "max turns"]) {
        format!("{name} stopped before it finished: the request needed more steps than a turn allows. Try asking for less at once.")
    } else if any(&["timed out", "timeout"]) {
        format!("{name} took too long to answer. Try again, or ask for something smaller.")
    } else {
        format!("{name} couldn't answer this time. Settings, health shows whether it is set up.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FIX-0099: a failed Claude Code run never becomes the keeper's answer, and its words name the cause.
    #[test]
    fn a_failed_result_line_is_a_failure_in_plain_words() {
        let signed_out = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#;
        assert!(failure_of(signed_out).unwrap().contains("signed out"));
        let limit = r#"{"type":"result","is_error":true,"result":"Claude AI usage limit reached|1765497600"}"#;
        assert!(failure_of(limit).unwrap().contains("usage limit"));
        let busy = r#"{"type":"result","is_error":true,"result":"API Error: 529 {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"request_id\":\"req_x\"}}"}"#;
        let said = failure_of(busy).unwrap();
        assert!(said.contains("busy") && !said.contains("req_x") && !said.contains('{'), "no raw text: {said}");
        let turns = r#"{"type":"result","subtype":"error_max_turns","is_error":false}"#;
        assert!(failure_of(turns).unwrap().contains("more steps"));
        let odd = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"/Users/x/.claude/thing.js:12 TypeError"}"#;
        let said = failure_of(odd).unwrap();
        assert!(!said.contains("/Users") && !said.contains("TypeError"), "no paths or stack: {said}");
        // A number in the message is not a status code.
        assert!(!words("claude", "Unexpected token at line 500 of /tmp/x").contains("busy"));
        assert!(words("claude", "API Error: 401 invalid x-api-key").contains("signed out"));
    }

    #[test]
    fn a_failed_result_is_not_read_as_the_answer() {
        let (mut steps, mut result) = (vec![], None);
        super::super::claude::read_line(r#"{"type":"result","is_error":true,"result":"Not logged in · Please run /login"}"#, &mut steps, &mut result);
        assert_eq!(result, None, "the CLI's message is never the keeper's reply");
        super::super::claude::read_line(r#"{"type":"result","is_error":false,"result":"{\"reply\":\"Done\"}"}"#, &mut steps, &mut result);
        assert!(result.is_some());
    }

    // FIX-0101: every engine's failure is plain words with that engine's own way back in.
    #[test]
    fn every_engine_says_its_failure_in_plain_words() {
        assert!(words("codex", "error: 401 Unauthorized, please run codex login").contains("`codex login`"));
        assert!(words("gemini", "Error: rate limit exceeded (429)").starts_with("Gemini's usage limit"));
        assert!(words("gemini", "Please set an Auth method in your settings.json").contains("signed out"));
        let hermes = from_raw("hermes", "Traceback (most recent call last):\n  File \"/opt/hermes/run.py\", line 3\nKeyError: 'x'");
        assert!(hermes.starts_with("Hermes couldn't answer") && !hermes.contains("/opt") && !hermes.contains("Traceback"), "{hermes}");
        assert!(from_ollama(true, false, "error sending request for url (http://127.0.0.1:11434/api/chat)").contains("isn't running"));
        assert!(from_ollama(false, true, "operation timed out").contains("too long"));
        assert!(!from_ollama(false, false, "Ollama answered 500 Internal Server Error").contains("http://"));
    }

    #[test]
    fn a_program_that_cannot_start_is_named_without_its_path() {
        let missing = std::path::PathBuf::from("/nonexistent/keeper-test/bin/codex");
        let Err(crate::kernel::DeskError::Brain(said)) = super::super::cli::spawn(&missing, &[], std::path::Path::new("/tmp"), false) else { panic!("it cannot start") };
        assert!(said.starts_with("codex could not be started") && !said.contains("/nonexistent") && !said.contains("os error"), "{said}");
    }

    #[tokio::test]
    async fn ollama_not_running_is_a_connect_error() {
        // Nothing listens on port 9 here: the same error Keeper sees when Ollama is closed. No
        // proxy, as Keeper's own client: a Mac's proxy setting must not turn this into another error.
        let e = reqwest::Client::builder().no_proxy().build().unwrap().get("http://127.0.0.1:9/").timeout(std::time::Duration::from_secs(5)).send().await.unwrap_err();
        assert!(e.is_connect(), "{e}");
        assert!(from_ollama(e.is_connect(), e.is_timeout(), &e.to_string()).contains("isn't running"));
    }

    #[test]
    fn an_answer_or_another_line_is_not_a_failure() {
        assert_eq!(failure_of(r#"{"type":"result","subtype":"success","is_error":false,"result":"{\"reply\":\"Done\"}"}"#), None);
        assert_eq!(failure_of(r#"{"type":"result","result":"{\"reply\":\"Done\"}"}"#), None);
        assert_eq!(failure_of(r#"{"type":"assistant","message":{"content":[]}}"#), None);
        assert_eq!(failure_of("not json"), None);
    }
}
