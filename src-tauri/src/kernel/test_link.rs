//! Testing only: the switches a developer's test copy runs under, shared by every module that
//! must behave differently there (the voice, the phone link, the assistant's `/run`). They live in
//! the kernel so no module reaches into another for them (DESK-ARCH-001: the voice once called
//! into the assistant for this). Never on in normal use.

/// The test link is on (KEEPER_TEST_LINK, set by the developer when starting a test copy).
pub fn enabled() -> bool {
    std::env::var_os("KEEPER_TEST_LINK").is_some()
}

/// With the test link on and the voice silenced (KEEPER_SILENT), every line the window asks the
/// voice to say is written to `spoken.jsonl` in the test copy's folder instead, so a harness can
/// hear what a person would (`scripts/bench/smoke.py`, a reply said twice).
pub fn record_spoken(text: &str, queue: bool) {
    if !enabled() {
        return;
    }
    use std::io::Write;
    let line = serde_json::json!({ "text": text, "queue": queue, "at": super::time::now_iso() }).to_string() + "\n";
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(super::paths::app_home().join("spoken.jsonl")) {
        let _ = f.write_all(line.as_bytes());
    }
}
