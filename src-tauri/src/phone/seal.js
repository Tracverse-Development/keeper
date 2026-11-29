// The phone link's seal, on the phone: ChaCha20-Poly1305 (RFC 8439), the same AEAD the Mac uses
// (`phone/seal.rs`, the chacha20poly1305 crate). Written out here because a page on plain HTTP
// has no `crypto.subtle`; `crypto.getRandomValues` (nonces) is available. Poly1305 uses BigInt.
// Tested against RFC 8439 section 2.8.2 and against the Mac's own seal (src/kernel/phone-seal.test.ts).
// Pasted into page.html where it says SEAL (`phone/server.rs`).
const Seal = (() => {
  const rotl = (v, c) => ((v << c) | (v >>> (32 - c))) >>> 0;
  const words = (bytes) => {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const out = new Uint32Array(bytes.length / 4);
    for (let i = 0; i < out.length; i++) out[i] = view.getUint32(i * 4, true);
    return out;
  };
  function block(key, counter, nonce) {
    const s = new Uint32Array(16);
    s.set([0x61707865, 0x3320646e, 0x79622d32, 0x6b206574]);
    s.set(key, 4);
    s[12] = counter >>> 0;
    s.set(nonce, 13);
    const x = s.slice();
    const q = (a, b, c, d) => {
      x[a] = (x[a] + x[b]) >>> 0; x[d] = rotl(x[d] ^ x[a], 16);
      x[c] = (x[c] + x[d]) >>> 0; x[b] = rotl(x[b] ^ x[c], 12);
      x[a] = (x[a] + x[b]) >>> 0; x[d] = rotl(x[d] ^ x[a], 8);
      x[c] = (x[c] + x[d]) >>> 0; x[b] = rotl(x[b] ^ x[c], 7);
    };
    for (let i = 0; i < 10; i++) {
      q(0, 4, 8, 12); q(1, 5, 9, 13); q(2, 6, 10, 14); q(3, 7, 11, 15);
      q(0, 5, 10, 15); q(1, 6, 11, 12); q(2, 7, 8, 13); q(3, 4, 9, 14);
    }
    const out = new Uint8Array(64);
    const view = new DataView(out.buffer);
    for (let i = 0; i < 16; i++) view.setUint32(i * 4, (x[i] + s[i]) >>> 0, true);
    return out;
  }
  function chacha(key, counter, nonce, data) {
    const k = words(key), n = words(nonce), out = new Uint8Array(data.length);
    for (let i = 0; i < data.length; i += 64) {
      const stream = block(k, counter + i / 64, n);
      for (let j = 0; j < 64 && i + j < data.length; j++) out[i + j] = data[i + j] ^ stream[j];
    }
    return out;
  }
  const little = (bytes) => { let v = 0n; for (let i = bytes.length - 1; i >= 0; i--) v = (v << 8n) | BigInt(bytes[i]); return v; };
  function poly1305(key, msg) {
    const r = little(key.subarray(0, 16)) & 0x0ffffffc0ffffffc0ffffffc0fffffffn;
    const s = little(key.subarray(16, 32));
    const p = (1n << 130n) - 5n;
    let h = 0n;
    for (let i = 0; i < msg.length; i += 16) {
      const chunk = msg.subarray(i, i + 16);
      h = ((h + (little(chunk) | (1n << BigInt(8 * chunk.length)))) * r) % p;
    }
    h = (h + s) & ((1n << 128n) - 1n);
    const tag = new Uint8Array(16);
    for (let i = 0; i < 16; i++) { tag[i] = Number(h & 0xffn); h >>= 8n; }
    return tag;
  }
  const pad = (n) => (16 - (n % 16)) % 16;
  function macInput(aad, ct) {
    const m = new Uint8Array(aad.length + pad(aad.length) + ct.length + pad(ct.length) + 16);
    m.set(aad, 0);
    m.set(ct, aad.length + pad(aad.length));
    const view = new DataView(m.buffer);
    view.setUint32(m.length - 16, aad.length, true);
    view.setUint32(m.length - 8, ct.length, true);
    return m;
  }
  const oneTimeKey = (key, nonce) => block(words(key), 0, words(nonce)).subarray(0, 32);
  /** `plain` sealed under `key` (32 bytes) and `nonce` (12), bound to `aad`: ciphertext then tag. */
  function seal(key, nonce, plain, aad) {
    const ct = chacha(key, 1, nonce, plain);
    const out = new Uint8Array(ct.length + 16);
    out.set(ct);
    out.set(poly1305(oneTimeKey(key, nonce), macInput(aad, ct)), ct.length);
    return out;
  }
  /** The plain bytes, or null when the seal does not open (wrong key, changed, other aad). */
  function open(key, nonce, sealed, aad) {
    if (sealed.length < 16) return null;
    const ct = sealed.subarray(0, sealed.length - 16), tag = sealed.subarray(sealed.length - 16);
    const want = poly1305(oneTimeKey(key, nonce), macInput(aad, ct));
    let diff = 0;
    for (let i = 0; i < 16; i++) diff |= want[i] ^ tag[i];
    return diff ? null : chacha(key, 1, nonce, ct);
  }
  const b64 = (bytes) => { let s = ''; for (const b of bytes) s += String.fromCharCode(b); return btoa(s); };
  const unb64 = (text) => Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
  const utf8 = (text) => new TextEncoder().encode(text);
  /** A request to `path`: `value` with the time, sealed, as the body the Mac opens. */
  function request(key, path, value) {
    const nonce = crypto.getRandomValues(new Uint8Array(12));
    return { n: b64(nonce), c: b64(seal(key, nonce, utf8(JSON.stringify({ ...value, at: Date.now() })), utf8(path))) };
  }
  /** The Mac's sealed reply to `path`, opened (null when it does not open). */
  function reply(key, path, body) {
    const plain = body && body.n && body.c ? open(key, unb64(body.n), unb64(body.c), utf8('reply ' + path)) : null;
    return plain ? JSON.parse(new TextDecoder().decode(plain)) : null;
  }
  return { seal, open, b64, unb64, request, reply };
})();
