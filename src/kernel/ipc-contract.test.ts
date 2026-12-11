// The contract between the window and Keeper's core (loop node N7): every command the window
// calls is registered in the core, every registered command exists and is called, and none is
// left unregistered; and every call sends the arguments its command takes, by the names Tauri
// gives them (camelCase). A renamed command or argument otherwise fails only when a person
// presses the button that calls it, as a button that does nothing or an "invalid args" error.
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

/** Parameters Tauri fills in itself; the window never sends them. */
const INJECTED = /^(?:tauri::)?(?:State|AppHandle|Window|WebviewWindow|Webview|ipc::Request|Request)\b/;

/** One command's parameters as the window must name them, and which it may leave out. */
export interface Parameters { names: string[]; optional: string[] }

/** snake_case → camelCase, as Tauri renames command arguments by default. */
export const camel = (name: string) => name.replace(/_([a-z0-9])/g, (_, c: string) => c.toUpperCase());

/** The text between the bracket at `open` and its match. */
function inside(text: string, open: number): string {
  const [o, c] = text[open] === '(' ? ['(', ')'] : text[open] === '{' ? ['{', '}'] : ['<', '>'];
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === o) depth++;
    else if (text[i] === c && --depth === 0) return text.slice(open + 1, i);
  }
  throw new Error(`no match for ${o} at ${open}`);
}

/** Split on commas that are not inside (), <>, [] or {}. */
function topLevel(list: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let part = '';
  for (const ch of list) {
    if ('(<[{'.includes(ch)) depth++;
    if (')>]}'.includes(ch)) depth--;
    if (ch === ',' && depth === 0) { parts.push(part); part = ''; } else part += ch;
  }
  parts.push(part);
  return parts.map((p) => p.trim()).filter(Boolean);
}

/** Each `#[tauri::command]` function's parameters, keyed by its name. */
export function commandParameters(source: string): Map<string, Parameters> {
  const found = new Map<string, Parameters>();
  const re = /#\[tauri::command([^\]]*)\]\s*(?:(?:\/\/[^\n]*|#\[[^\]]*\])\s*)*pub(?:\([a-z]+\))?\s+(?:async\s+)?fn\s+([a-z0-9_]+)\s*(<[^(]*>)?\s*\(/g;
  for (const m of source.matchAll(re)) {
    const keepSnake = /rename_all\s*=\s*"snake_case"/.test(m[1]);
    const params = topLevel(inside(source, m.index! + m[0].length - 1))
      .map((p) => p.replace(/^mut\s+/, ''))
      .map((p) => ({ name: p.slice(0, p.indexOf(':')).trim(), type: p.slice(p.indexOf(':') + 1).trim() }))
      .filter((p) => !INJECTED.test(p.type));
    const name = (n: string) => (keepSnake ? n : camel(n));
    found.set(m[2], { names: params.map((p) => name(p.name)), optional: params.filter((p) => /^Option</.test(p.type)).map((p) => name(p.name)) });
  }
  return found;
}

/** One call in the window: the command, the keys it sends, and whether a spread adds more. */
export interface Call { command: string; keys: string[]; spreads: string[] }

/** Every `invoke('name', { … })` in `source`, with the keys of its argument object. */
export function calls(source: string): Call[] {
  const out: Call[] = [];
  for (const m of source.matchAll(/\binvoke(?:<[^()]*>)?\(\s*'([a-z0-9_]+)'\s*(,\s*)?/g)) {
    const after = m.index! + m[0].length;
    if (!m[2]) { out.push({ command: m[1], keys: [], spreads: [] }); continue; }
    assert.equal(source[after], '{', `invoke('${m[1]}') must pass its arguments as an object literal`);
    const entries = topLevel(inside(source, after));
    out.push({
      command: m[1],
      keys: entries.filter((e) => !e.startsWith('...')).map((e) => e.split(':')[0].trim()),
      spreads: entries.filter((e) => e.startsWith('...')).map((e) => e.slice(3).trim()),
    });
  }
  return out;
}

/** The fields a spread adds, for the spreads ipc.ts uses (read from their declared types). */
function spreadFields(call: Call): string[] {
  // The window's types live in src/kernel/ipc*.ts; a spread type found nowhere fails the test.
  const declared = (type: string) => {
    for (const file of readdirSync(join(root, 'src/kernel')).filter((f) => /^ipc.*\.ts$/.test(f) && !f.endsWith('.test.ts'))) {
      const text = readFileSync(join(root, 'src/kernel', file), 'utf8');
      const at = text.search(new RegExp(`(?:interface|type)\\s+${type}\\b[^{]*\\{`));
      if (at >= 0) return [...inside(text, text.indexOf('{', at)).matchAll(/^\s*([a-zA-Z0-9_]+)\??:/gm)].map((f) => f[1]);
    }
    assert.fail(`the type ${type}, spread into invoke('${call.command}'), is not declared in src/kernel/ipc*.ts`);
  };
  return call.spreads.flatMap((spread) => {
    const param = ipc.match(new RegExp(`\\(([^()]*\\b${spread}\\s*:\\s*([A-Za-z0-9_]+|\\{[^}]*\\})[^()]*)\\)\\s*=>\\s*invoke[^(]*\\(\\s*'${call.command}'`));
    assert.ok(param, `invoke('${call.command}') spreads ${spread}: its type must be a named type or an inline object`);
    const type = param[2];
    return type.startsWith('{') ? [...type.matchAll(/([a-zA-Z0-9_]+)\??:/g)].map((f) => f[1]) : declared(type);
  });
}

test('every call sends the arguments its command takes, by the names Tauri gives them', () => {
  const params = new Map(rustFiles(core).flatMap((f) => [...commandParameters(readFileSync(f, 'utf8'))]));
  const problems: string[] = [];
  for (const call of calls(ipc)) {
    const p = params.get(call.command);
    if (!p) continue; // a missing command is the name test's failure
    const sent = [...call.keys, ...spreadFields(call)];
    for (const key of sent) if (!p.names.includes(key)) problems.push(`${call.command}: sends ${key}, which it does not take (it takes ${p.names.join(', ') || 'nothing'})`);
    for (const name of p.names) if (!sent.includes(name) && !p.optional.includes(name)) problems.push(`${call.command}: never sends ${name}, which it needs`);
  }
  assert.deepEqual(problems, []);
});

test('the argument readers catch drift (they are not vacuous)', () => {
  const rust = '#[tauri::command]\npub async fn chat_turns(state: State<\'_, AppState>, keeper: Option<String>, chat_id: String, app: AppHandle) -> Result<()> {}\n#[tauri::command(rename_all = "snake_case")]\npub fn raw_one(the_id: u8) {}';
  assert.deepEqual(commandParameters(rust).get('chat_turns'), { names: ['keeper', 'chatId'], optional: ['keeper'] });
  assert.deepEqual(commandParameters(rust).get('raw_one'), { names: ['the_id'], optional: [] });
  assert.deepEqual(calls("invoke<A>('a', { id, change: { x: 1, y }, ...rest }); invoke('b')"), [{ command: 'a', keys: ['id', 'change'], spreads: ['rest'] }, { command: 'b', keys: [], spreads: [] }]);
  const params = new Map(rustFiles(core).flatMap((f) => [...commandParameters(readFileSync(f, 'utf8'))]));
  assert.ok(params.size >= 100, `the core's commands were read (${params.size})`);
  assert.equal(calls(ipc).length, calledNames(ipc).length, 'every call was read');
});

