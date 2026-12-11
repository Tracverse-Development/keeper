//! The phone link's request loop (tiny_http, one thread). Routes:
//!   GET  /            the chat page (holds no data; the key stays in the URL fragment)
//!   POST /api/hello   who the assistant is
//!   POST /api/turn    {"text": "...", "chat"?, "mode"?} → the reply   (20 turns a minute)
//!   POST /api/plan    {"token", "approve"} → the plan approved or refused
//!
//! Every API request and reply is sealed (`seal`: ChaCha20-Poly1305 under the key in the QR
//! code); a request that does not open is refused. Testing only (KEEPER_TEST_LINK, a developer's
//! test copy): the same routes also take plain JSON with the link's token as a Bearer header,
//! plus `/api/window-turn`, so the bench scripts can drive the app without a seal of their own.

use std::collections::VecDeque;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tiny_http::{Header, Method, Request, Response};

use super::seal;
use crate::kernel::events;
use crate::state::AppState;

const PAGE: &str = include_str!("page.html");
const SEAL_JS: &str = include_str!("seal.js");
/// A sealed body is base64: a 4 KB message is about 5.5 KB on the wire.
const MAX_BODY: u64 = 8192;
const TURNS_PER_MINUTE: usize = 20;
const EXPIRED: &str = "This link has expired. Scan the code on your Mac again.";

/// Compare without leaking how many leading characters matched.
pub fn same_token(given: &str, expected: &str) -> bool {
    given.len() == expected.len() && given.bytes().zip(expected.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static header")
}

fn send(req: Request, status: u16, content_type: &str, body: String) {
    let res = Response::from_string(body)
        .with_status_code(status)
        .with_header(header("Content-Type", content_type))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Frame-Options", "DENY"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Content-Security-Policy", "default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'self'"));
    let _ = req.respond(res);
}

fn json_reply(req: Request, status: u16, value: Value) {
    send(req, status, "application/json", value.to_string());
}

/// The test link's plain request: its token as a Bearer header (test copies only).
fn plain_allowed(req: &Request, token: &str) -> bool {
    crate::assistant::test_drive::enabled()
        && req.headers().iter().find(|h| h.field.equiv("Authorization")).and_then(|h| h.value.as_str().strip_prefix("Bearer ")).is_some_and(|given| same_token(given, token))
}

/// How a request arrived, so its reply goes back the same way.
enum Came {
    Sealed,
    Plain,
}

pub fn spawn(server: Arc<tiny_http::Server>, token: String, key: [u8; 32], app: AppHandle) {
    std::thread::spawn(move || {
        let mut recent: VecDeque<Instant> = VecDeque::new();
        let mut seen = seal::Seen::default();
        let page = PAGE.replace("/*SEAL*/", SEAL_JS);
        for mut req in server.incoming_requests() {
            let path = req.url().split('?').next().unwrap_or("/").to_string();
            if req.method() == &Method::Get && path == "/" {
                send(req, 200, "text/html; charset=utf-8", page.clone());
                continue;
            }
            if req.method() != &Method::Post || !path.starts_with("/api/") {
                json_reply(req, 404, json!({ "error": "not found" }));
                continue;
            }
            let mut raw = String::new();
            if req.as_reader().take(MAX_BODY).read_to_string(&mut raw).is_err() {
                json_reply(req, 400, json!({ "error": "That message could not be read." }));
                continue;
            }
            let (came, body) = if plain_allowed(&req, &token) {
                (Came::Plain, serde_json::from_str(&raw).unwrap_or_default())
            } else {
                match seal::open(&key, &path, &raw, &mut seen, chrono::Utc::now().timestamp_millis()) {
                    Some(body) => (Came::Sealed, body),
                    None => {
                        json_reply(req, 401, json!({ "error": EXPIRED }));
                        continue;
                    }
                }
            };
            let (status, value) = route(&app, &path, &body, &came, &mut recent);
            let wire = match came {
                Came::Sealed => seal::close(&key, &path, &value),
                Came::Plain => value,
            };
            json_reply(req, status, wire);
        }
    });
}

/// One API request, opened: the status and the answer (sealed by the caller when it came sealed).
fn route(app: &AppHandle, path: &str, body: &Value, came: &Came, recent: &mut VecDeque<Instant>) -> (u16, Value) {
    let state = app.state::<AppState>();
    match path {
        "/api/hello" => {
            let keeper = state.active_keeper().ok();
            (200, json!({ "name": keeper.as_ref().map(|k| k.name.as_str()).unwrap_or("Keeper"), "graph": keeper.as_ref().map(|k| k.graph_id.as_str()).unwrap_or("") }))
        }
        "/api/turn" => {
            recent.retain(|t| t.elapsed() < Duration::from_secs(60));
            if recent.len() >= TURNS_PER_MINUTE {
                return (429, json!({ "error": "Slow down a little, then try again." }));
            }
            recent.push_back(Instant::now());
            let text = body["text"].as_str().unwrap_or_default().chars().take(4000).collect::<String>();
            // Continue a chat the phone started (its id came back with the last reply).
            let chat: String = body["chat"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_hexdigit()).take(32).collect();
            // The chat's mode, when the phone (or a test) names one; validated by run_turn.
            let mode: String = body["mode"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_lowercase()).take(20).collect();
            // The Mac's clipboard is read only for someone at the Mac, never from a phone on
            // the network (review finding).
            if crate::sdk::packs::clipboard::asks_for_clipboard(&text) {
                return (200, json!({ "reply": "I only work on copied text at the Mac itself, not from the phone.", "chat": chat }));
            }
            // Only a test copy may say a turn is at the Mac (`Access::Change` abilities).
            let at_mac = matches!(came, Came::Plain) && body["atMac"].as_bool() == Some(true);
            let result = tauri::async_runtime::block_on(crate::assistant::run_phone_turn(app, &state, &chat, &text, &mode, at_mac));
            turn_answer(app, &text, result)
        }
        // Approve or refuse a plan the keeper showed (the phone sees its steps and token).
        "/api/plan" => {
            let plan: String = body["token"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_hexdigit()).take(64).collect();
            let approve = body["approve"].as_bool().unwrap_or(false);
            let result = tauri::async_runtime::block_on(crate::assistant::approval::decide(app, &state, &plan, approve));
            turn_answer(app, if approve { "Approve and do it" } else { "Don't" }, result)
        }
        // Testing only: the message is typed into the window, which sends and speaks it as a
        // person's own (`test://send`); a harness reads what was said.
        "/api/window-turn" if matches!(came, Came::Plain) => {
            let _ = app.emit(events::TEST_SEND, json!({ "text": body["text"].as_str().unwrap_or_default() }));
            (202, json!({ "sent": true }))
        }
        _ => (404, json!({ "error": "not found" })),
    }
}

/// A turn's answer for the phone: the reply, who answered, timings, and any plan to approve.
fn turn_answer(app: &AppHandle, said: &str, result: crate::kernel::Result<crate::assistant::TurnResult>) -> (u16, Value) {
    match result {
        Ok(result) => {
            let _ = app.emit(events::PHONE_TURN, json!({ "said": said, "result": &result }));
            let plan = result.panels.iter().find_map(|p| match p {
                crate::stage::Panel::Approval { id, token, steps, .. } => Some(json!({ "token": token, "steps": steps, "keep": id.starts_with("keep-") })),
                _ => None,
            });
            (200, json!({ "reply": result.reply, "mind": result.mind.label, "chat": result.chat, "panels": result.panels.len(), "panelSpecs": result.panels, "mode": result.mode, "switched": result.switched, "timings": result.timings, "plan": plan, "learned": result.learned.iter().map(|f| &f.text).collect::<Vec<_>>() }))
        }
        Err(e) => (400, json!({ "error": e.to_string() })),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn token_comparison() {
        assert!(super::same_token("abc", "abc"));
        assert!(!super::same_token("abd", "abc"));
        assert!(!super::same_token("ab", "abc"));
    }

    #[test]
    fn the_page_carries_the_seal() {
        assert!(super::PAGE.contains("/*SEAL*/"), "page.html marks where seal.js goes");
        assert!(super::SEAL_JS.contains("const Seal"));
    }
}
