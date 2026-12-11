// The module rule (loop node N6): which core module may use which. ARCHITECTURE.md's
// "Dependency rule" is the map; this test reads it and every `crate::<module>` the core's
// non-test code names, and fails on a use the rule doesn't allow. Known crossings that should
// not exist are listed in CROSSINGS, which may only shrink (KNOWN_ISSUES DESK-ARCH-001).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

const root = new URL('..', import.meta.url).pathname;
const core = join(root, 'src-tauri/src');
const map = readFileSync(join(root, 'ARCHITECTURE.md'), 'utf8');

/** The composition root wires everything together: it may use any module. */
const ROOT = new Set(['lib', 'main', 'commands', 'state']);
/** Every module may use the kernel (the rule says so in words). */
const SHARED = 'kernel';
/** Uses that break the layering and are to be removed, "from->to". Shrink only. */
const CROSSINGS = new Set<string>(['dkg->memory', 'memory->keepers', 'memory->state', 'voice->assistant']);

function rsFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? rsFiles(path) : name.endsWith('.rs') ? [path] : [];
  });
}

/** A test file: `tests.rs`, `test.rs`, `*_tests.rs`, `*_test.rs` (the live tests) or anything under a `tests/` folder. */
const isTestFile = (path: string) => /(^|[/_])tests?\.rs$/.test(path) || path.includes(`${sep}tests${sep}`);

/** The module a core file belongs to: its first folder, or a top-level file's name. */
const moduleOf = (path: string) => relative(core, path).split(sep)[0].replace(/\.rs$/, '');

/** `source` with comments, strings and character literals blanked to spaces (same length), so
 *  braces and `crate::` are read only where they are code. */
export function codeOnly(source: string): string {
  const out = source.split('');
  const blank = (from: number, to: number) => { for (let k = from; k < to; k++) if (out[k] !== '\n') out[k] = ' '; };
  let i = 0;
  while (i < source.length) {
    const c = source[i];
    if (c === '/' && source[i + 1] === '/') {
      const end = source.indexOf('\n', i);
      const stop = end < 0 ? source.length : end;
      blank(i, stop);
      i = stop;
    } else if (c === '/' && source[i + 1] === '*') {
      const end = source.indexOf('*/', i + 2);
      const stop = end < 0 ? source.length : end + 2;
      blank(i, stop);
      i = stop;
    } else if (/^b?r#*"/.test(source.slice(i, i + 9)) && !/\w/.test(source[i - 1] ?? '')) {
      // A raw string (r"…", r#"…"#) or raw byte string (br"…"): backslashes are not escapes.
      if (c === 'b') i++;
      const hashes = source.slice(i + 1).match(/^#*/)![0];
      const end = source.indexOf(`"${hashes}`, i + 2 + hashes.length);
      const stop = end < 0 ? source.length : end + 1 + hashes.length;
      blank(i, stop);
      i = stop;
    } else if (c === '"') {
      let j = i + 1;
      while (j < source.length && source[j] !== '"') j += source[j] === '\\' ? 2 : 1;
      blank(i, j + 1);
      i = j + 1;
    } else if (c === "'" && (source[i + 2] === "'" || source[i + 1] === '\\')) {
      const end = source.indexOf("'", i + 2);
      const stop = end < 0 ? i + 1 : end + 1;
      blank(i, stop);
      i = stop;
    } else {
      i++;
    }
  }
  return out.join('');
}

/** `source` as code only, without its test items: each `#[cfg(test)]` and the item after it (a
 *  `mod x;` line, or a braced block to its matching brace). Code after a test item stays. */
export function withoutTests(source: string): string {
  let code = codeOnly(source);
  for (let at = code.indexOf('#[cfg(test)]'); at >= 0; at = code.indexOf('#[cfg(test)]', at)) {
    const semi = code.indexOf(';', at);
    const open = code.indexOf('{', at);
    let end = code.length;
    if (semi >= 0 && (open < 0 || semi < open)) {
      end = semi + 1;
    } else if (open >= 0) {
      let depth = 0;
      for (let k = open; k < code.length; k++) {
        if (code[k] === '{') depth++;
        else if (code[k] === '}' && --depth === 0) { end = k + 1; break; }
      }
    }
    code = code.slice(0, at) + code.slice(end);
  }
  return code;
}

/** The top-level modules one file's non-test code names. */
export function usesIn(source: string): Set<string> {
  const code = withoutTests(source);
  const used = new Set<string>();
  for (const m of code.matchAll(/crate::(\w+)/g)) used.add(m[1]);
  // `crate::{a::{b, c}, d}`: the names at the list's own level, read to its matching brace.
  for (let at = code.indexOf('crate::{'); at >= 0; at = code.indexOf('crate::{', at + 1)) {
    let depth = 0;
    let part = '';
    for (let k = at + 'crate::'.length; k < code.length; k++) {
      const c = code[k];
      if (c === '{' && ++depth === 1) continue;
      if (c === '}' && --depth === 0) { used.add(part.trim().split(/::|\s/)[0]); break; }
      if (c === ',' && depth === 1) { used.add(part.trim().split(/::|\s/)[0]); part = ''; continue; }
      if (depth === 1) part += c;
    }
  }
  used.delete('');
  return used;
}

/** The rule as ARCHITECTURE.md writes it: `a → b (why), c`; clauses for one module join. */
export function allowedBy(text: string): Map<string, Set<string>> {
  const at = text.indexOf('Dependency rule');
  assert.ok(at >= 0, 'ARCHITECTURE.md has a Dependency rule');
  const rule = text.slice(at, text.indexOf('\n\n', at));
  const allowed = new Map<string, Set<string>>();
  for (const m of rule.matchAll(/`(\w+) → ([^`]+)`/g)) {
    const targets = m[2].replace(/\([^)]*\)/g, '').split(',').map((t) => t.trim()).filter(Boolean);
    const set = allowed.get(m[1]) ?? new Set<string>();
    targets.forEach((t) => set.add(t));
    allowed.set(m[1], set);
  }
  return allowed;
}

/** Every "from->to" use in the core's non-test code. */
function edges(): Set<string> {
  const modules = new Set(rsFiles(core).map(moduleOf));
  const found = new Set<string>();
  for (const file of rsFiles(core).filter((f) => !isTestFile(f))) {
    const from = moduleOf(file);
    for (const to of usesIn(readFileSync(file, 'utf8'))) {
      if (to !== from && modules.has(to)) found.add(`${from}->${to}`);
    }
  }
  return found;
}

test('modules use only what ARCHITECTURE.md allows them (or a listed crossing)', () => {
  const allowed = allowedBy(map);
  const broken = [...edges()].filter((e) => {
    const [from, to] = e.split('->');
    return !ROOT.has(from) && to !== SHARED && !allowed.get(from)?.has(to) && !CROSSINGS.has(e);
  });
  assert.deepEqual(broken.sort(), [], 'add the use to the Dependency rule with why, or remove it');
});

test('every listed crossing still exists (the list only shrinks)', () => {
  const now = edges();
  assert.deepEqual([...CROSSINGS].filter((c) => !now.has(c)), [], 'remove the fixed crossing from CROSSINGS and close it in KNOWN_ISSUES');
});

test('the rule and the scanner really read something', () => {
  const allowed = allowedBy(map);
  assert.ok(allowed.get('sdk')?.has('assistant') && allowed.get('brain')?.has('connectors'), 'clauses for one module join');
  assert.ok(!allowed.get('sdk')?.has('panels'), 'notes in brackets are not modules');
  assert.deepEqual([...usesIn('use crate::{memory::Fact, brain};\nlet x = crate::dkg::y();\n// crate::voice\n#[cfg(test)]\nmod t { fn a() { crate::phone::x(); } }')].sort(), ['brain', 'dkg', 'memory']);
  assert.deepEqual([...usesIn('#[cfg(test)]\nmod tests;\nfn real() { crate::stage::x(); }\n#[cfg(test)]\n#[path = "a_tests.rs"]\nmod a;\nfn more() { crate::pim::y(); }')].sort(), ['pim', 'stage'], 'code after a test item is still read');
  assert.deepEqual([...usesIn('let s = "https://x { crate::voice";\nlet c = \'{\';\n#[cfg(test)]\nmod t { fn a() { let _ = "}"; crate::phone::x(); } }\nfn b() { crate::pim::y(); }')], ['pim'], 'strings and braces in them are not code');
  assert.deepEqual([...usesIn('use crate::{memory::{Fact, Chat}, voice, pim};')].sort(), ['memory', 'pim', 'voice'], 'a nested list keeps the names after it');
  assert.deepEqual([...usesIn('let p = br"C:\\";\nfn a() { crate::voice::x(); }')], ['voice'], 'a raw byte string ends at its quote');
  assert.ok(edges().size > 40, 'the core was scanned');
});
