# Security log

Append-only. `### YYYY-MM-DD — title` with **Where / Severity / Status** bullets.

### 2026-11-25 — Phone link exposes the assistant on the local network (by design, guarded)
- **Where:** `src-tauri/src/phone/` (tiny_http on the LAN address)
- **Severity:** Medium
- **Status:** Mitigated. Off by default; a fresh 256-bit token per start, carried in the URL fragment (never in a request line), compared in constant time; every `/api/*` route requires it; 4 KB body cap; 20 turns a minute; no-store, frame-deny and CSP headers; replies rendered as text only. Open: plain HTTP on the LAN (DESK-PHONE-TLS-001).

### 2026-11-25 — Agent engines can act on the computer when allowed
- **Where:** `src-tauri/src/brain/engines/` (claude, codex, gemini, hermes)
- **Severity:** Medium
- **Status:** Flagged (DESK-ACT-001). Off by default, explicit switch with a plain warning; chat turns disallow acting tools; every tool call is written to the DKG as a `desk:Action`.

### 2026-11-25 — ElevenLabs key handling
- **Where:** `src-tauri/src/voice/eleven.rs`, `platform/macos.rs`
- **Severity:** Low
- **Status:** Done. The key goes from the settings field straight to the login Keychain (security-framework, never argv or a file), is read per call, never returned to the window; only api.elevenlabs.io is called; voice ids are validated before they reach a URL.

### 2026-11-25 — Updater signing key
- **Where:** `~/.tauri/umoja-desk-updater.key`, backup in umoja-ark `/secure`
- **Severity:** High if lost or leaked
- **Status:** Done. Updates are verified against the public key in tauri.conf.json; the private key never enters the repo.

### 2026-11-25 — ElevenLabs key pasted in chat (accepted-risk class)
- **Where:** the owner's ElevenLabs key was pasted into the build session so it could be installed; it therefore exists in that session's transcript (and the Foreman prompt ledger). It was written only to the macOS Keychain, never to a file or the repo.
- **Severity:** Low
- **Status:** Noted; rotate the key at ElevenLabs at the owner's convenience and paste the new one in Settings → Voice.

### 2026-11-25 — Keys moved from the Keychain to Keeper's private store (supersedes the Keychain entry above)
- **Where:** `src-tauri/src/kernel/secrets.rs` (`~/Library/Application Support/Keeper/secrets.json`, 0600, atomic writes, cached in memory)
- **Severity:** Low (design change, recorded)
- **Status:** Done. Without a Developer ID, macOS ties Keychain access to each build's hash, so every update and every read prompted the owner. The private store has the trust boundary of per-user app config (FileVault at rest), works on every OS and never prompts. Revisit with a Developer ID (Keychain with a team-based designated requirement).

### 2026-11-25 — Panels people work in, and approve-before-acting (0.6)
- **Where:** `src-tauri/src/stage/cap.rs`, `assistant/approval.rs`, `assistant/actions.rs`, `src/stage/expression.ts`
- **Severity:** Medium (design review, recorded)
- **Status:** Done. Engines are untrusted writers: an `approval` or `facts` panel from an engine is dropped (only the core makes them, so a model cannot fake a plan the person "approved" or invent facts with working Forget buttons). Plans are kept in memory under a random 96-bit one-use token; `plan_decide` takes the plan by token, so the window cannot submit its own plan text. Panel actions are a closed, typed set; fact ids are checked as 16 hex characters before a retraction or pin is written. The what-if evaluator is a hand-written parser over numbers, the panel's own variable names and a fixed function list (never `eval`/`Function`; `constructor`, member access and brackets refused, tested). Remaining gap: DESK-APPROVAL-001.

### 2026-11-25 — The approved plan is enforced, not only instructed (0.6.1)
- **Where:** `src-tauri/src/brain/guard.rs`, `brain/engines/{cli,claude,codex}.rs`, `assistant/turn.rs`
- **Severity:** Medium (closes most of DESK-APPROVAL-001)
- **Status:** Done. An approved plan builds a `PlanGuard` (its paths, and whether it deletes or sends). Every streamed tool call is checked; a change to a path outside the plan, or a delete/send the plan does not include, stops the engine process at once (`cli::run` kills it) and the keeper says what it refused. Read-only tools and commands stay allowed. Proven live on Claude Code. Limits recorded in DESK-APPROVAL-001 (Codex after-the-fact, Gemini/Hermes unguarded, relative paths).

### 2026-11-26 — Forgotten facts copied into the action log; test copies writing to the real graph
- **Where:** `assistant/turn.rs` (ask-memory outcomes), `keepers/mod.rs` (`install_base`)
- **Severity:** Medium (erasure incomplete: a forgotten fact's words stayed in a memory-lookup record) / Low (test data into the real kit graph, empty when checked).
- **Status:** Fixed (FIX-0021, FIX-0022). Memory lookups store only their heading; test copies get their own home graph. The conversation's own turns still hold what was said until the chat is deleted (by design: deleting a chat erases its turns).

### 2026-11-28 — The phone link's token and conversation crossed the Wi-Fi in the clear
- **Where:** `src-tauri/src/phone/` (server, page), DESK-PHONE-TLS-001
- **Severity:** Medium (anyone on the same Wi-Fi could read the token from a request header and then talk to the keeper, and read every message)
- **Status:** Mitigated 2026-11-28. Requests and replies are sealed with ChaCha20-Poly1305 under a fresh 256-bit key carried only in the QR code's URL fragment (never sent); each is bound to its route, refused unless it opens, accepted once (nonces kept 25 minutes) and only within 10 minutes of the Mac's clock. The Bearer token is no longer sent, except by a developer's test copy (KEEPER_TEST_LINK). The phone's seal is checked against RFC 8439 and against the running app (`scripts/bench/sealed.mjs`, release smoke). Open: the page is still served over HTTP (an active attacker on the Wi-Fi could alter it), and the phone's own microphone needs https.


### 2026-12-11 — An approved plan was held only by stopping the engine after it showed a call
- **Where:** `src-tauri/src/brain/guard.rs`, `brain/engines/claude.rs`; fixed in `brain/plan_hook.rs` (FIX-0077)
- **Severity:** Medium
- **Status:** Fixed for Claude Code: every tool call of an approved plan's run is judged by a PreToolUse hook (`keeper --plan-guard <plan>`) BEFORE it runs, by the same rules as the streaming guard, and a call outside the plan is refused (proven live: the outside write never happened). The streaming guard still ends the run there. The plan travels in the hook's command line, so no warm spare carries it; an unreadable plan or request fails closed to reading only. Open: Codex reports a command after it ran, and Gemini and Hermes stream no steps (DESK-APPROVAL-001).

### 2026-12-11 — An acting engine could reach Keeper's own settings, keys and the node's token
- **Where:** `src-tauri/src/brain/engines/claude.rs` (acting runs, `bypassPermissions`); fixed in `brain/keep_hook.rs` (FIX-0078)
- **Severity:** Medium
- **Status:** Fixed for Claude Code: a PreToolUse hook (`keeper --keep-guard`) refuses, before it runs, any call that names Keeper's app folder or a memory node home (settings, secrets, the child lock, the node's `auth.token` and keys), reading included, and `sudo` / whole-disk or home-folder wipes. Closes the prompt-injection path from a page the engine read to switching off approval or exfiltrating the node token. Open: Codex, Gemini and Hermes have no such hook (DESK-ACT-001).

### 2026-12-11 — Lasting memory could be written by text the keeper read (memory poisoning)
- **Where:** `src-tauri/src/assistant/turn.rs` (remember / forget); fixed in `assistant/grounding.rs` (FIX-0079)
- **Severity:** Medium
- **Status:** Fixed: on any turn that read outside material (a file, the browser page, engine tool steps, connector reads), a fact is kept only if its names, numbers and addresses and at least one meaning word came from the person's own words that turn, and a forget must share a word with them; refused facts are named in the reply. Proven live (3 facts the mind took from a planted file, 0 kept). Open: facts the person asks Keeper to take FROM a file are refused too, until a confirm card exists (DESK-GROUND-001).

### 2026-12-11 — Engines Keeper cannot check before each command could still act on the computer
- **Where:** `src-tauri/src/brain/engines/` (codex `danger-full-access`, gemini `--yolo`, hermes), `assistant/turn.rs`; fixed by FIX-0080
- **Severity:** Medium
- **Status:** Fixed: only an engine whose every command Keeper judges before it runs may act (today Claude Code); Codex, Gemini and Hermes are talking-only, enforced where the turn is built and again where every engine is called. Re-enabling one needs its before-each-command check proven live (Codex has PreToolUse hooks; needs a signed-in test run). Same day: Hermes's `-z` one-shot mode loaded its own terminal, file and computer-use tools with approvals bypassed even on talking turns; those now pass `--toolsets todo`. Open: Codex and Gemini talking turns can still READ any file (DESK-READ-ENGINES-001).

### 2026-12-11 — Talking engines could read Keeper's own secrets
- **Where:** Keeper, `brain/engines/codex.rs` and `gemini.rs` talking turns (DESK-READ-ENGINES-001).
- **Severity:** Medium (a prompt-injected chat turn could read the node token and settings and repeat them back).
- **Status:** Fixed (FIX-0081, writes narrowed by FIX-0083): the OS sandbox fences Codex and Gemini off Keeper's places; Gemini refused where no sandbox exists. End-to-end model run still owed (no signed-in Codex, no Gemini here).
