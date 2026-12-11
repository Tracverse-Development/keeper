// The contract between the window and Keeper's core (loop node N7): every command the window
// calls is registered in the core, every registered command exists and is called, and none is
// left unregistered. A renamed or forgotten command otherwise fails only when a person presses
// the button that calls it, as a button that does nothing.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = new URL('../..', import.meta.url).pathname;
const core = join(root, 'src-tauri/src');
const ipc = readFileSync(join(root, 'src/kernel/ipc.ts'), 'utf8');
const lib = readFileSync(join(core, 'lib.rs'), 'utf8');

function rustFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? rustFiles(path) : name.endsWith('.rs') ? [path] : [];
  });
}

/** The command names the window calls: `invoke<T>('name', …)` (the type may hold quoted words). */
export function calledNames(source: string): string[] {
  return [...source.matchAll(/\binvoke(?:<[^()]*>)?\(\s*'([a-z0-9_]+)'/g)].map((m) => m[1]);
}

/** The names in `tauri::generate_handler![ … ]`, the last path segment of each entry. */
export function registeredNames(source: string): string[] {
  const block = source.match(/generate_handler!\[([\s\S]*?)\]/);
  assert.ok(block, 'lib.rs has a generate_handler! list');
  return block[1].split(',').map((e) => e.trim()).filter(Boolean).map((e) => e.split('::').pop() as string);
}

/** The functions marked `#[tauri::command]` (doc comments and other attributes may sit between). */
export function commandFunctions(source: string): string[] {
  return [...source.matchAll(/#\[tauri::command[^\]]*\]\s*(?:(?:\/\/[^\n]*|#\[[^\]]*\])\s*)*pub(?:\([a-z]+\))?\s+(?:async\s+)?fn\s+([a-z0-9_]+)/g)].map((m) => m[1]);
}

const sorted = (names: string[]) => [...new Set(names)].sort();
const only = (a: string[], b: string[]) => sorted(a.filter((n) => !b.includes(n)));

test('every command the window calls is read by this guard (none is skipped)', () => {
  const calls = (ipc.match(/\binvoke\b/g) ?? []).length - (ipc.match(/import\s*\{[^}]*\binvoke\b/g) ?? []).length;
  assert.equal(calledNames(ipc).length, calls, 'an invoke whose command name is not a plain quoted word cannot be checked; write it as invoke(\'name\', …)');
});

test('the window and the core agree on every command name', () => {
  const called = sorted(calledNames(ipc));
  const registered = sorted(registeredNames(lib));
  assert.deepEqual(only(called, registered), [], 'called by the window but not registered in lib.rs generate_handler!');
  assert.deepEqual(only(registered, called), [], 'registered in lib.rs but never called by the window (remove it, or call it)');
});

test('every #[tauri::command] function is registered, and every registration names one', () => {
  const defined = sorted(rustFiles(core).flatMap((f) => commandFunctions(readFileSync(f, 'utf8'))));
  const registered = sorted(registeredNames(lib));
  assert.deepEqual(only(defined, registered), [], 'a #[tauri::command] function not in generate_handler! can never be called');
  assert.deepEqual(only(registered, defined), [], 'generate_handler! names a function not marked #[tauri::command]');
});

test('the readers catch drift (they are not vacuous)', () => {
  assert.deepEqual(calledNames("invoke<'a' | 'b'>('memory_forget', { id }); invoke('brief_now')"), ['memory_forget', 'brief_now']);
  assert.deepEqual(registeredNames('tauri::generate_handler![\n  a::b::one,\n  two,\n]'), ['one', 'two']);
  assert.deepEqual(commandFunctions('#[tauri::command]\n/// What it does.\n#[allow(dead_code)]\npub async fn three(x: u8) {}'), ['three']);
  assert.ok(calledNames(ipc).length >= 100 && registeredNames(lib).length >= 100, 'the real files were read');
});
