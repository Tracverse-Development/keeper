//! When Claude Code fails, it still ends with a `"type":"result"` line, marked `is_error`, whose
//! text is the CLI's own message ("Not logged in · Please run /login", a usage limit, an API
//! error). That text is never the keeper's answer (FIX-0099): the turn fails with plain words
//! that name the cause and what to do, and the built-in mind answers meanwhile, with its note.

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
    Some(words(raw))
}

/// A run that ended with no result line: plain words for the person; the raw stderr stays in
/// Keeper's own log, where it can be read to diagnose.
pub fn from_stderr(stderr: &str) -> String {
    crate::kernel::log::error("mind", &format!("Claude Code failed: {}", super::cli::short(stderr, 200)));
    words(stderr)
}

/// What a Claude Code failure means for the person, from its own message or stderr. Never the
/// raw text: it can hold paths, request ids or a stack, and it is not addressed to them.
pub fn words(raw: &str) -> String {
    let said = raw.to_lowercase();
    let any = |marks: &[&str]| marks.iter().any(|m| said.contains(m));
    if any(&["not logged in", "/login", "invalid api key", "oauth", "authentication", "error: 401"]) {
        "Claude Code is signed out. Sign in again (run `claude` in Terminal, then /login), and I'll use it next time.".into()
    } else if any(&["usage limit", "rate limit", "rate_limit", "error: 429", "limit reached", "credit balance"]) {
        "Claude's usage limit is reached for now. It resets later; until then I'll answer with the built-in mind.".into()
    } else if any(&["overloaded", "api error: 5", "internal server error", "api error"]) {
        "Claude is busy or having trouble right now. Try again in a minute.".into()
    } else if any(&["max_turns", "max turns"]) {
        "Claude stopped before it finished: the request needed more steps than a turn allows. Try asking for less at once.".into()
    } else if any(&["timed out", "timeout"]) {
        "Claude took too long to answer. Try again, or ask for something smaller.".into()
    } else {
        "Claude Code couldn't answer this time. Settings, health shows whether it is set up.".into()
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
        assert!(!words("Unexpected token at line 500 of /tmp/x").contains("busy"));
        assert!(words("API Error: 401 invalid x-api-key").contains("signed out"));
    }

    #[test]
    fn a_failed_result_is_not_read_as_the_answer() {
        let (mut steps, mut result) = (vec![], None);
        super::super::claude::read_line(r#"{"type":"result","is_error":true,"result":"Not logged in · Please run /login"}"#, &mut steps, &mut result);
        assert_eq!(result, None, "the CLI's message is never the keeper's reply");
        super::super::claude::read_line(r#"{"type":"result","is_error":false,"result":"{\"reply\":\"Done\"}"}"#, &mut steps, &mut result);
        assert!(result.is_some());
    }

    #[test]
    fn an_answer_or_another_line_is_not_a_failure() {
        assert_eq!(failure_of(r#"{"type":"result","subtype":"success","is_error":false,"result":"{\"reply\":\"Done\"}"}"#), None);
        assert_eq!(failure_of(r#"{"type":"result","result":"{\"reply\":\"Done\"}"}"#), None);
        assert_eq!(failure_of(r#"{"type":"assistant","message":{"content":[]}}"#), None);
        assert_eq!(failure_of("not json"), None);
    }
}
