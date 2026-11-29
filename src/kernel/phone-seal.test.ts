// The phone page's seal (src-tauri/src/phone/seal.js) is RFC 8439 ChaCha20-Poly1305: the same
// vector the Mac's own seal is checked on (phone/seal.rs), so the two always open each other.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

interface Seal {
  seal: (key: Uint8Array, nonce: Uint8Array, plain: Uint8Array, aad: Uint8Array) => Uint8Array;
  open: (key: Uint8Array, nonce: Uint8Array, sealed: Uint8Array, aad: Uint8Array) => Uint8Array | null;
  request: (key: Uint8Array, path: string, value: object) => { n: string; c: string };
  reply: (key: Uint8Array, path: string, body: { n: string; c: string }) => unknown;
  b64: (bytes: Uint8Array) => string;
  unb64: (text: string) => Uint8Array;
}

const source = readFileSync(new URL('../../src-tauri/src/phone/seal.js', import.meta.url), 'utf8');
const Seal = runInNewContext(`${source}; Seal`, { btoa, atob, crypto, TextEncoder, TextDecoder, Uint8Array, Uint32Array, DataView, BigInt, JSON, Date, String }) as Seal;
const hex = (bytes: Uint8Array) => Buffer.from(bytes).toString('hex');
const bytes = (...b: number[]) => new Uint8Array(b);

test('RFC 8439 section 2.8.2: the sealed words and the tag', () => {
  const key = Uint8Array.from({ length: 32 }, (_, i) => 0x80 + i);
  const nonce = bytes(0x07, 0, 0, 0, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47);
  const aad = bytes(0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7);
  const plain = new TextEncoder().encode("Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.");
  const sealed = Seal.seal(key, nonce, plain, aad);
  assert.equal(hex(sealed.subarray(sealed.length - 16)), '1ae10b594f09e26a7e902ecbd0600691');
  assert.equal(hex(sealed.subarray(0, 16)), 'd31a8d34648e60db7b86afbc53ef7ec2');
  assert.equal(new TextDecoder().decode(Seal.open(key, nonce, sealed, aad)!), new TextDecoder().decode(plain));
  const changed = sealed.slice();
  changed[3] ^= 1;
  assert.equal(Seal.open(key, nonce, changed, aad), null, 'a changed byte does not open');
  assert.equal(Seal.open(key, nonce, sealed, bytes(1)), null, 'nor other bound words');
});

test('a request carries the time and opens only on its own path; nothing readable on the wire', () => {
  const key = Uint8Array.from({ length: 32 }, (_, i) => i);
  const body = Seal.request(key, '/api/turn', { text: 'what is on tomorrow' });
  assert.ok(!JSON.stringify(body).includes('tomorrow'));
  const opened = JSON.parse(new TextDecoder().decode(Seal.open(key, Seal.unb64(body.n), Seal.unb64(body.c), new TextEncoder().encode('/api/turn'))!));
  assert.equal(opened.text, 'what is on tomorrow');
  assert.ok(Math.abs(opened.at - Date.now()) < 5000);
  // A reply as the Mac seals it: bound to "reply " + the path.
  const nonce = bytes(...Array(12).fill(5));
  const reply = { n: Seal.b64(nonce), c: Seal.b64(Seal.seal(key, nonce, new TextEncoder().encode('{"reply":"Hi"}'), new TextEncoder().encode('reply /api/turn'))) };
  assert.deepEqual(Seal.reply(key, '/api/turn', reply), { reply: 'Hi' });
  assert.equal(Seal.reply(key, '/api/plan', reply), null);
});

test('a long message (many blocks) round-trips', () => {
  const key = Uint8Array.from({ length: 32 }, (_, i) => 255 - i);
  const nonce = bytes(...Array(12).fill(1));
  const plain = new TextEncoder().encode('x'.repeat(5000));
  assert.equal(Seal.open(key, nonce, Seal.seal(key, nonce, plain, bytes()), bytes())!.length, 5000);
});
