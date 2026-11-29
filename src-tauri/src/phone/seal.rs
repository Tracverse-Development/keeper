//! The phone link's seal (DESK-PHONE-TLS-001): every request and reply between the phone and
//! the Mac is ChaCha20-Poly1305 under a random key that only the QR code carries, in the URL
//! fragment (browsers never send a fragment), so nothing readable crosses the Wi-Fi: not the
//! key, not the conversation. A request that does not open is refused; one that opens is
//! accepted once (its nonce is remembered) and only near the Mac's own time, so a request
//! copied off the network cannot be sent again. The phone's half is `seal.js`.
//!
//! Wire shape, both ways: `{"n": base64(12-byte nonce), "c": base64(ciphertext + tag)}`; the
//! request is bound to its path, the reply to "reply " + its path, so neither can be moved to
//! another route. The opened request carries `at`, the phone's clock in milliseconds.
//!
//! What it does not do: the page itself (which holds no secret) still arrives over plain HTTP,
//! so someone able to change traffic on the Wi-Fi could change the page; and a phone browser
//! still allows its own microphone only on https (keyboard dictation works).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde_json::{json, Value};

/// How far the phone's clock may be from the Mac's.
const SKEW_MS: i64 = 10 * 60 * 1000;
/// How long a nonce is remembered (longer than the skew both ways).
const REMEMBER: Duration = Duration::from_secs(25 * 60);
/// The most nonces remembered (far more than the link's rate limit allows in `REMEMBER`).
const MOST: usize = 5000;

/// The nonces already accepted, newest last.
#[derive(Default)]
pub struct Seen {
    nonces: VecDeque<(Instant, [u8; 12])>,
}

impl Seen {
    /// Remembers `nonce`; false when it was already used.
    fn first_time(&mut self, nonce: [u8; 12]) -> bool {
        while self.nonces.front().is_some_and(|(at, _)| at.elapsed() > REMEMBER) || self.nonces.len() >= MOST {
            self.nonces.pop_front();
        }
        if self.nonces.iter().any(|(_, n)| *n == nonce) {
            return false;
        }
        self.nonces.push_back((Instant::now(), nonce));
        true
    }
}

/// A fresh key, and its form in the QR code's fragment (base64url, no padding).
pub fn fresh_key() -> crate::kernel::Result<([u8; 32], String)> {
    let mut key = [0u8; 32];
    getrandom::getrandom(&mut key).map_err(|e| crate::kernel::DeskError::Io(e.to_string()))?;
    Ok((key, base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(key)))
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

/// The request `body` sent to `path`, opened: its JSON, when it opens under `key`, was never sent
/// before and was made near `now_ms`. None for anything else.
pub fn open(key: &[u8; 32], path: &str, body: &str, seen: &mut Seen, now_ms: i64) -> Option<Value> {
    let wire: Value = serde_json::from_str(body).ok()?;
    let nonce: [u8; 12] = b64().decode(wire["n"].as_str()?).ok()?.try_into().ok()?;
    let sealed = b64().decode(wire["c"].as_str()?).ok()?;
    let plain = ChaCha20Poly1305::new(Key::from_slice(key)).decrypt(Nonce::from_slice(&nonce), Payload { msg: &sealed, aad: path.as_bytes() }).ok()?;
    let value: Value = serde_json::from_slice(&plain).ok()?;
    let at = value["at"].as_i64()?;
    ((now_ms - at).abs() <= SKEW_MS && seen.first_time(nonce)).then_some(value)
}

/// `value` sealed as the reply to `path`, with a fresh nonce.
pub fn close(key: &[u8; 32], path: &str, value: &Value) -> Value {
    let mut nonce = [0u8; 12];
    if getrandom::getrandom(&mut nonce).is_err() {
        return json!({ "error": "The Mac could not seal its answer." });
    }
    let aad = format!("reply {path}");
    match ChaCha20Poly1305::new(Key::from_slice(key)).encrypt(Nonce::from_slice(&nonce), Payload { msg: value.to_string().as_bytes(), aad: aad.as_bytes() }) {
        Ok(sealed) => json!({ "n": b64().encode(nonce), "c": b64().encode(sealed) }),
        Err(_) => json!({ "error": "The Mac could not seal its answer." }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8439 section 2.8.2, the same vector `src/kernel/phone-seal.test.ts` checks `seal.js` on.
    #[test]
    fn the_seal_is_rfc_8439_chacha20_poly1305() {
        let key: Vec<u8> = (0x80..=0x9f).collect();
        let nonce = [0x07, 0, 0, 0, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47];
        let aad = [0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7];
        let plain = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let sealed = ChaCha20Poly1305::new(Key::from_slice(&key)).encrypt(Nonce::from_slice(&nonce), Payload { msg: plain, aad: &aad }).unwrap();
        assert_eq!(hex::encode(&sealed[sealed.len() - 16..]), "1ae10b594f09e26a7e902ecbd0600691");
        assert_eq!(hex::encode(&sealed[..16]), "d31a8d34648e60db7b86afbc53ef7ec2");
    }

    fn sealed_request(key: &[u8; 32], path: &str, value: Value, nonce: [u8; 12]) -> String {
        let sealed = ChaCha20Poly1305::new(Key::from_slice(key)).encrypt(Nonce::from_slice(&nonce), Payload { msg: value.to_string().as_bytes(), aad: path.as_bytes() }).unwrap();
        json!({ "n": b64().encode(nonce), "c": b64().encode(sealed) }).to_string()
    }

    #[test]
    fn a_request_opens_once_on_its_own_path_and_near_now() {
        let key = [7u8; 32];
        let now = 1_764_300_000_000;
        let body = sealed_request(&key, "/api/turn", json!({ "text": "hi", "at": now }), [1; 12]);
        let mut seen = Seen::default();
        assert_eq!(open(&key, "/api/turn", &body, &mut seen, now).unwrap()["text"], "hi");
        assert!(open(&key, "/api/turn", &body, &mut seen, now).is_none(), "the same request twice: a replay");
        assert!(open(&key, "/api/plan", &sealed_request(&key, "/api/turn", json!({ "at": now }), [2; 12]), &mut seen, now).is_none(), "moved to another route");
        assert!(open(&[8u8; 32], "/api/turn", &sealed_request(&key, "/api/turn", json!({ "at": now }), [3; 12]), &mut seen, now).is_none(), "another key");
        assert!(open(&key, "/api/turn", &sealed_request(&key, "/api/turn", json!({ "at": now - SKEW_MS - 1 }), [4; 12]), &mut seen, now).is_none(), "too old");
        assert!(open(&key, "/api/turn", &sealed_request(&key, "/api/turn", json!({ "text": "no time" }), [5; 12]), &mut seen, now).is_none(), "no time");
        assert!(open(&key, "/api/turn", "{\"text\":\"plain\"}", &mut seen, now).is_none(), "not sealed");
    }

    #[test]
    fn a_reply_opens_only_as_the_reply_to_its_path() {
        let key = [9u8; 32];
        let reply = close(&key, "/api/turn", &json!({ "reply": "Hello" }));
        let nonce = b64().decode(reply["n"].as_str().unwrap()).unwrap();
        let sealed = b64().decode(reply["c"].as_str().unwrap()).unwrap();
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
        let plain = cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &sealed, aad: b"reply /api/turn" }).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&plain).unwrap()["reply"], "Hello");
        assert!(cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &sealed, aad: b"/api/turn" }).is_err());
        assert!(!reply.to_string().contains("Hello"), "nothing readable on the wire");
    }
}
