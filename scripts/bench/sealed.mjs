// The phone link, sealed, end to end: the page's own seal (src-tauri/src/phone/seal.js) against
// the running test copy. Run by smoke.py:  node scripts/bench/sealed.mjs <test link>
// Proves: a sealed hello and turn open and are answered sealed; the same request sent again is
// refused (replay); a plain request with no token is refused; nothing readable is on the wire.
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const source = readFileSync(new URL('../../src-tauri/src/phone/seal.js', import.meta.url), 'utf8');
const Seal = runInNewContext(`${source}; Seal`, { btoa, atob, crypto, TextEncoder, TextDecoder, Uint8Array, Uint32Array, DataView, BigInt, JSON, Date, String });
const [base, fragment] = process.argv[2].split('/#');
const key = Seal.unb64(new URLSearchParams(fragment).get('k'));
let failed = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'}  sealed link: ${what}`); if (!ok) failed++; };

// Every request has its own time limit, so a stalled step is named instead of the whole run
// hanging until smoke.py kills it (DESK-RELEASE-FLAKE-001).
const send = async (path, body, seconds) => {
  const r = await fetch(base + path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(seconds * 1000) });
  return { status: r.status, wire: await r.json().catch(() => ({})) };
};
const post = (path, body, seconds = 45) => send(path, body, seconds).catch((e) => {
  console.log(`FAIL  sealed link: ${path} gave no answer in ${seconds} s (${e.name})`);
  process.exit(1);
});

// The test copy may still be moving its memory at start: wait for a sealed hello to open (each
// try sealed afresh, since a sealed request is accepted once), at most READY_SECONDS.
const READY_SECONDS = 40;
const ready = async () => {
  const until = Date.now() + READY_SECONDS * 1000;
  for (;;) {
    const r = await send('/api/hello', Seal.request(key, '/api/hello', {}), 10).catch(() => null);
    if ((r && r.status === 200) || Date.now() > until) return r;
    await new Promise((done) => setTimeout(done, 1000));
  }
};

const hello = (await ready()) || { status: 0, wire: {} };   // never opened: the check below fails and says so
const greeted = Seal.reply(key, '/api/hello', hello.wire);
check(hello.status === 200 && greeted && typeof greeted.name === 'string', `hello opens (${greeted && greeted.name})`);
check(!JSON.stringify(hello.wire).includes(greeted ? greeted.name : '?'), 'the reply on the wire holds nothing readable');
if (!greeted) process.exit(1);   // the test copy never opened the link: the rest would only wait

const body = Seal.request(key, '/api/turn', { text: 'Snooze' });
const turned = await post('/api/turn', body);
const answer = Seal.reply(key, '/api/turn', turned.wire);
check(turned.status === 200 && answer && /snooze/i.test(answer.reply), `a sealed turn is answered (${answer && answer.reply.slice(0, 60)})`);
check(!JSON.stringify(body).toLowerCase().includes('snooze'), 'the request on the wire holds nothing readable');

const replay = await post('/api/turn', body);
check(replay.status === 401, `the same request again is refused (${replay.status})`);
const plain = await post('/api/turn', { text: 'Snooze' });
check(plain.status === 401, `a plain request without the test token is refused (${plain.status})`);
const wrongKey = await post('/api/hello', Seal.request(new Uint8Array(32), '/api/hello', {}));
check(wrongKey.status === 401, `another key is refused (${wrongKey.status})`);

process.exit(failed ? 1 : 0);
