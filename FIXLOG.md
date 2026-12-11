# FIXLOG

Append-only memory of every solved bug: root cause and guard. Format:
`### FIX-NNNN — title (YYYY-MM-DD)` with **Area / Symptom / Root cause / Fix / Guard / Evidence** bullets.

### FIX-0001 — Forgotten facts were still recalled (2026-11-25)
- **Area:** `src-tauri/src/memory/queries.rs`, `memory/mod.rs`
- **Symptom:** After a retraction, the fact still appeared in recall (found before release, on the live node).
- **Root cause:** `FILTER NOT EXISTS` across two Knowledge Assets; Working Memory scopes patterns to one asset (LES-001).
- **Fix:** A separate bounded `RETRACTIONS` query; facts filtered in Rust; counts subtract retractions.
- **Guard:** `memory::queries::tests::every_query_is_bounded_and_typed` fails on `NOT EXISTS`/`MINUS`.
- **Evidence:** probe graph `umoja-desk-probe` on node 10.0.26: retraction row present, cross-asset join empty.

### FIX-0002 — The microphone was refused silently; Umoja Desk never appeared in Privacy settings (2026-11-25)
- **Area:** `src-tauri/tauri.conf.json` (bundle.macOS), `src-tauri/Entitlements.plist`
- **Symptom:** "Allow microphone and speech" did nothing visible; System Settings > Privacy & Security > Microphone did not list Umoja Desk (founder, v0.1).
- **Root cause:** Tauri signs the app and its sidecar with the hardened runtime (`flags=0x10002(adhoc,runtime)`); without the `com.apple.security.device.audio-input` entitlement macOS denies microphone access without prompting. (A separate crash report came from launching the helper from a shell, where the responsible process is the terminal app, whose Info.plist has no usage strings; not a bug in the app.)
- **Fix:** `Entitlements.plist` with `com.apple.security.device.audio-input`, wired as `bundle.macOS.entitlements`.
- **Guard:** `src/structure.test.ts` "the bundle declares the microphone entitlement" (config + plist checked).
- **Evidence:** `codesign -d --entitlements -` on the v0.1 bundle: none; on v0.2: audio-input true.

### FIX-0003 — The Keychain asked for permission again and again (2026-11-25)
- **Area:** `src-tauri/src/kernel/secrets.rs` (was `platform::secret_*` over the login Keychain)
- **Symptom:** macOS asked for Keychain access repeatedly while Keeper spoke with ElevenLabs (founder).
- **Root cause:** an ad-hoc-signed app's designated requirement is its build hash (`codesign -dr -` → `cdhash H"…"`); Keychain ACLs follow it, so "Always Allow" never survives a rebuild or update, and the key was read on every spoken reply.
- **Fix:** keys live in Keeper's private store (0600 file in the app folder), read once and cached.
- **Guard:** `kernel::secrets::tests::saves_reads_and_removes_privately` (0600 checked); `structure.test.ts` "no Keychain calls" (no `security-framework`, no `security add-generic-password`).
- **Evidence:** `codesign -dr - /Applications/Keeper.app` → `designated => cdhash H"61f4…"`.

### FIX-0004 — A reopened chat lost its scenes (2026-11-25)
- **Area:** `src-tauri/src/memory/catalog.rs` (question `chat-turns`)
- **Symptom:** caught before release by the live test: a turn's Stage panels were stored on the node, but reopening the chat returned none.
- **Root cause:** the query read `?panels` in an `OPTIONAL` block but its `SELECT` did not list it, so the value never left the store.
- **Fix:** `SELECT … ?panels`.
- **Guard:** `catalog::tests::every_optional_value_is_selected`; live test `live_scenes_come_back_with_their_chat` (quotes, braces, newlines round-trip exactly).
- **Evidence:** direct query showed the stored JSON; after the fix the live test passes.

### FIX-0005 — A second write under the same asset name was retried forever; saving a soul twice failed (2026-11-25)
- **Area:** `src-tauri/src/dkg/client.rs`, `memory/mod.rs` (`write`), `memory/outbox.rs`, `keepers/kit/inventory.rs`, `memory/scene_cache.rs`
- **Symptom:** caught before release by the live tests: saving the same soul a second time failed with `409 KA_ASSERTION_ALREADY_FINALIZED`; the same answer would have sent any repeated record to the outbox, where it retried on every later write and never left (the "waiting" count only grew). The scene cache (new in 0.6) would have hit it on every re-cache.
- **Root cause:** a Working Memory asset is finalized when written, so a second write under its name is refused (409). The client turned every non-2xx into `DeskError::Node`, and `Memory::write` treats `Node` as "the node is down, keep it for later".
- **Fix:** 409 is its own error (`DeskError::Exists`). `write` reports it as "already in memory" (not queued); the outbox drops it; `ensure_graph` accepts it (the node answers 409 for an existing graph too). Records meant to change (souls, kit items, cached scenes) are written as new versions named by their time; readers take the newest (`ORDER BY DESC(?at)`).
- **Guard:** live tests `live_same_record_twice_is_not_queued`, `live_kit_soul_round_trip` (saves twice), `live_scene_cache_round_trip`.
- **Evidence:** `first: wm-sealed / again: already in memory`; every live node test passes (soul, scene, remember/recall/forget, streaks, catalog, reminders).

### FIX-0006 — In the collapsed keepers rail the active highlight sat off-centre from the keeper (2026-11-25)
- **Area:** `src/keepers/keepers.css` (rail mode)
- **Symptom:** founder's screenshot: the gold "active" box behind the robot badge stuck out up and to the left of it.
- **Root cause:** the rail leaves 40px inside its padding, but a keeper button is 52px (6px padding + 38px badge + border); squeezed to 40px, its fill stayed in the narrowed box while the badge overflowed 7px to the right.
- **Fix:** in rail mode the button has no padding, frame or fill and centres the badge; the badge alone shows active (gold edge, glow) and hover. The toggle is sized for the rail too.
- **Guard:** `src/keepers/rail.test.ts`.
- **Evidence:** headless WebKit measurement, badge left minus button left: before 7px, after 0px (all three rows); before shot reproduces the screenshot, after shows one frame.

### FIX-0007 — The double-blink guard never held: a double blink could chain into a triple (2026-11-25)
- **Area:** `src/character/blink.ts` (was `Animator.stepBlink`)
- **Symptom:** None reported; found while extracting the blink scheduler into a pure, tested helper. About 3% of blinks became three or more in a row.
- **Root cause:** The "no third blink" check read `pendingDoubleBlink`, which was always reset to false just before the next blink started, so every blink could draw another double.
- **Fix:** The scheduler remembers whether the playing blink is the second of a double (`secondOfDouble`) and never draws a double from it.
- **Guard:** `src/character/blink.test.ts` "a drawn double blink follows quickly, and never three in a row" (random fixed at 0, which always draws).
- **Evidence:** the test failed on the extracted original logic ("a triple blink") and passes with the fix.

### FIX-0008 — Recall silently ignored everything older than a keeper's newest 200 facts (2026-11-25)
- **Area:** `src-tauri/src/memory/queries.rs` (FACTS, RETRACTIONS)
- **Symptom:** found by the round-4 scale test: with 1,000 facts in a graph, the oldest 800 were never loaded, so a keeper that had learned a lot forgot its early facts with no sign of it.
- **Root cause:** the facts query carried `LIMIT 200` (and retractions `LIMIT 1000`), sized for per-turn querying; ranking only ever saw the newest 200.
- **Fix:** both limits raised to 5,000 (still bounded); hot memory loads them once per graph, so the cost is paid at the first recall only (94 ms cold for 1,000 facts; hot recall 7.5 ms).
- **Guard:** live test `live_scale_thousand_facts` asserts the oldest of 1,000 facts is in hot memory; `queries::tests::every_query_is_bounded_and_typed` keeps the queries bounded.
- **Evidence:** before: 200 facts loaded, oldest missing; after: 1000 loaded, oldest present.

### FIX-0009 — Keeper's own memory node never came back after a reboot (2026-11-25)
- **Area:** `src-tauri/src/dkg/own_node.rs` (new), `lib.rs` (launch)
- **Symptom:** found reading the code after the round-2 VM test: the node Keeper installs is started once, during setup; after a reboot or a crash nothing started it, so recall failed and the keeper answered without memory.
- **Root cause:** no launch-time check; the DKG daemon has no login item of its own.
- **Fix:** at launch, when the node in use is Keeper's own and does not answer, `dkg start` runs with Keeper's Node.js and Keeper waits up to a minute for it. A node the person runs themselves is never started or stopped.
- **Guard:** `own_node::tests::only_keepers_own_node_is_ever_started_or_stopped`; the VM reboot test in round 2.
- **Evidence:** VM: after quitting Keeper the daemon kept running, after deleting the app too (removal now stops it).

### FIX-0010 — With the memory node stopped, every turn failed with "Finish setup first" (2026-11-25)
- **Area:** `src-tauri/src/dkg/node.rs` (`locate`)
- **Symptom:** round-5 VM test: after the node stopped, the phone link and the window got HTTP 400 "Keeper is not connected to a memory node yet. Finish setup first." for every message.
- **Root cause:** a stopped node removes its `api.port`; `locate` needed it, so no client could be built and the turn aborted before it could answer without memory.
- **Fix:** `locate` falls back to the node's configured `apiPort` (config.json); the turn then answers (hot memory or none) and queues its writes in the outbox.
- **Guard:** `node::tests::a_stopped_node_is_found_by_its_configured_port`; VM test (turns answered in 3–13 ms with the node down).
- **Evidence:** before: 400 on every turn; after: answers, writes held (5 → 7 in the outbox).

### FIX-0011 — A memory node that died mid-session stayed dead, and its writes waited forever (2026-11-25)
- **Area:** `src-tauri/src/dkg/own_node.rs` (`watch`), `assistant/turn.rs`
- **Symptom:** round-5 VM test: hot memory hid the dead node (turns still answered and remembered), so nothing restarted it; the outbox only flushed on the next successful write, which never came.
- **Root cause:** restart only at launch (FIX-0009); the outbox flush rode on a successful write.
- **Fix:** a watchdog every 20 s starts Keeper's own node if it stopped answering (single flight) and flushes the outbox once it answers; a recall failure also triggers a restart at once.
- **Guard:** VM test; `own_node` only ever touches Keeper's own node (`is_own` test).
- **Evidence:** node killed mid-session → back (200) within a minute, outbox 3 → 0; after a cold relaunch the graph held the facts learned while the node was down.

### FIX-0012 — A System Administrator keeper took 6–19 s to its first words on every message (2026-11-25)
- **Area:** assistant turn routing (`assistant/source.rs`, `assistant/approval.rs`, new `assistant/intent.rs`), `brain/guard.rs`
- **Symptom:** founder: "asking anything takes a long time". On the founder's setup (keeper #1, the System Administrator role, acting on, ask before acting) "hello" took 6.2 s to first words and a lesson 13–19 s; the bench said 0.7 s because it only ever ran a Companion keeper that never acts.
- **Root cause:** a keeper that may act was treated as acting on EVERY turn: each message first went through a silent plan-only Opus call (no live text), then, when the plan was empty, a second full Opus call with tools; the quick model and the scene cache were both skipped for acting keepers, and tool-mode turns never matched a warm spare.
- **Fix:** a turn gets tools only when its words ask for computer work (`intent::wants_computer`, no model). Other turns are chat turns (quick model, warm spare, scene cache); their engine may answer `"needsComputer": true` and the turn is run again as computer work. The plan step is one streamed call whose answer IS the turn's answer when nothing needs to change, and a plan made only of "look" steps runs at once under a read-only guard (`PlanGuard::read_only`). The guard now reads chained shell commands piece by piece (`cd ~ && find … | head` is a read; a substituted command, a redirect into a file or `find -delete` is not).
- **Guard:** unit tests `assistant::intent::tests`, `approval::tests` (look-only plans), `guard::tests::a_looking_turn_stops_at_any_change`; the bench's `PROFILE=admin` runs the founder's own setup (`scripts/bench/run.sh`) and two computer turns.
- **Evidence:** admin bench, release build: first words median 7,968 ms → 480 ms, p90 13,192 → 849 ms; "hello" 6,167 → 731 ms; repeated lesson 13,110 → 25 ms (cache); "Tidy up my desktop" plans in 2.7 s first words.

### FIX-0013 — "Forget" only hid a fact; its words stayed on the node (2026-11-25)
- **Area:** memory erasure (`memory/mod.rs` `erase_fact`, `dkg/client.rs` `discard`), the three forget paths (spoken "forget", the facts panel's Forget, `memory_forget_fact`)
- **Symptom:** after "forget my old address" the fact was no longer recalled, but its triples stayed in the node's Working Memory (a retraction is additive), so the person's words were never actually erased (DESK-ERASE-001).
- **Root cause:** Keeper assumed DKG writes could not be undone; the node has a per-asset Working Memory discard (`POST /api/knowledge-assets/{name}/wm/discard`, `dkg ka discard`) that removes even a sealed asset.
- **Fix:** one erase path, `Memory::erase_fact`: discard the fact's asset (`desk-fact-<id>`, one asset per fact), update hot memory; write a retraction only when the node cannot discard (offline, still in the outbox). All three forget paths call it.
- **Guard:** live test `live_remember_recall_forget` runs a raw query for the fact's text before (finds it) and after forgetting (finds nothing); `discard` refuses names that are not Keeper's own (`desk-…`).
- **Evidence:** probe on the bench graph: an asset written (`wm-sealed`), queried (found), discarded (`{"discarded": true}`), queried (empty); memory live tests 10/10.

### FIX-0014 — Unused engine spares lived until Keeper quit, ~265 MB each (2026-11-25)
- **Area:** warm spares (`brain/engines/warm.rs`), app start (`lib.rs`)
- **Symptom:** the founder's Keeper held two idle Claude Code spares 58 and 73 minutes old (265 MB and 268 MB resident) though spares are meant to retire after 20 minutes.
- **Root cause:** a spare's age was only checked when a turn tried to TAKE it (or `fill` looked at its key); a spare nobody asked for again (another mode or model) was never looked at, so it never retired.
- **Fix:** `warm::prune()` drops every spare that is too old or has exited (spares are `kill_on_drop`, so dropping ends the process); `warm::spawn_sweeper()` runs it every minute from app start.
- **Guard:** unit test `the_sweep_ends_spares_that_are_too_old_or_gone` (an old spare retired, a fresh one kept).
- **Evidence:** `ps` on the founder's Mac before the fix (PIDs 53019, 71594); cargo test --lib warm 2/2.

### FIX-0015 — Every chat saw every other chat's last messages as its own (2026-11-25)
- **Area:** recall (`memory::recall`, `memory::thread`, `queries::RECENT_TURNS`, hot memory), the turn prompt (`brain::prompt::turn_message`)
- **Symptom:** founder: in the chat "Hey how are you?", "what did I ask you here?" was answered with a question from another chat ("what is going on with your foreman application").
- **Root cause:** the turn's "recent conversation" was the keeper's last 6 turns across ALL chats, given to the engine as one conversation.
- **Fix:** recent turns now carry their chat; recall gives the engine the CURRENT chat's last 6 exchanges ("This chat so far (its own train of thought)") and, separately, one labelled line per other recent chat ("Other chats going on (SEPARATE topics…)"), so it knows about them without mixing them in; hot memory keeps 40 recent turns to split. Facts stay one shared memory (design: docs/design/keeper-modes.md).
- **Guard:** unit test `thread_tests::a_chat_sees_its_own_thread_and_only_names_the_others`; live memory tests pass.
- **Evidence:** real Keeper (bench), two chats: in chat B "What did I ask you in this chat?" -> "you asked, 'Hey how are you?' That is the only message so far."; "what was the other chat about?" -> "planning your trip to Tobago".

### FIX-0016 — Looking at the computer was stopped by `ps`, and the stop message read a command line aloud (2026-11-25)
- **Area:** `brain::guard` (read commands, verdict wording), `brain::engines::stopped_by_plan`, the acting instructions (`brain::prompt::ACTING`)
- **Symptom:** founder: "Foreman looks blank" ended "I stopped… (ls /Applications … | grep -i fore; mdfind … ps aux | grep …)", and the voice read the command ("dash grep…").
- **Root cause:** `ps` (and pgrep, lsof, which…) were not known read commands, so the read-only guard stopped a harmless look; the verdict and the reply embedded `step.detail` (the raw command) and paths.
- **Fix:** more read commands (ps, pgrep, lsof, uptime, whoami, which, sw_vers, uname, system_profiler, basename, dirname, realpath); verdicts name a place by its name, never a path or command; the stopped reply says what to do next in words; the acting instructions forbid commands, flags, code and long paths in the spoken reply.
- **Guard:** guard test `the_founders_look_was_a_read_and_verdicts_are_words_not_commands` (the exact command passes; verdicts contain no "/", "~" or command text).
- **Evidence:** cargo test --lib guard 5/5.

### FIX-0017 — Reading the disk was stopped: quoted patterns and system report tools were taken for changes (2026-11-26)
- **Area:** `brain::guard` (read-only checks)
- **Symptom:** "How much free space is on my disk?" in System Administrator mode ended "I stopped. I was only going to look…".
- **Root cause:** the engine ran `df -H …; diskutil info / | grep -iE "Container (Total|Free)|Volume …"`: the guard split the chain on the `|` INSIDE the quoted grep pattern, so `Free)` looked like an unknown command; and `diskutil` (and other report tools) were not known reads at all.
- **Fix:** quoted strings are blanked before a chain is split (`unquoted`); report tools read with their reading sub-commands only (`diskutil list/info/apfs list`, `defaults read`, `launchctl list/print`, `networksetup -get…/-list…`, `scutil --get`, `pmset -g`, `sysctl` without `=`, `vm_stat`, `top`); their changing forms stay refused.
- **Guard:** guard test `disk_and_system_reports_are_reads_and_their_changing_forms_are_not` (the exact command passes; `diskutil eraseDisk`, `apfs deleteVolume`, `defaults write`, `sysctl -w`, `pmset sleep 0`, `launchctl unload`, and a real `rm` after a quoted echo are stopped).
- **Evidence:** real Keeper (bench): the same question now answers "about 559 gigabytes free out of roughly 995".

### FIX-0018 — Two saves of a soul, item or mode in the same second could come back in the wrong order (2026-11-26)
- **Area:** `keepers::kit::inventory` (save_soul, save_variant, save_mode, definitions)
- **Symptom:** found by the new mode live test: an edited mode then a reset within one second came back still edited.
- **Root cause:** versions were ordered only by `prov:generatedAtTime`, which has one-second steps; equal times came back in any order.
- **Fix:** every definition carries a millisecond save counter (`seq`); `definitions()` orders by it after the node's order (records from before stay first and in their order). Applies to souls, wardrobe items and modes.
- **Guard:** live test `live_modes_save_reload_and_reset_on_the_kit_graph` (save then reset in the same second ends reset).
- **Evidence:** memory live tests 14/14.

### FIX-0019 — A harmless network look was stopped: the guard judged a command cut at 160 characters (2026-11-26)
- **Area:** `brain/engines/claude.rs` `read_line`, `brain/guard.rs`, `platform/read_commands.rs`
- **Symptom:** In System Administrator mode, "show me what's going on with my home network" always answered "I stopped. I was only going to look…".
- **Root cause:** each tool call's input was shortened to 160 characters for the live phase text, and the SAME shortened copy went to the plan guard. A long chain of reads ended in "…" mid-word, which never matches a read command. Network tools (netstat, arp, ndp, route get, ipconfig get…, tailscale status, dscacheutil -q) and pipe filters (cut, tr, sed/awk in reading forms) were also missing.
- **Fix:** the guard gets the full input (up to 4,000 characters; anything longer is cut and refused); the phase text stays short. Network reads were added in their reading forms only, and full-path programs count by name only from system folders or /Applications. A stopped look gets one retry, told why it was stopped.
- **Guard:** `reads_tool_calls_and_the_result` (a long command reaches the guard whole), `the_founders_look_was_a_read…` (the real device-scan command), read_commands tests (reads pass; `ifconfig en0 down`, `sed -i`, `tailscale up`, `~/bin/ls`, `/usr/bin/../../Users/x/ls` refused).
- **Evidence:** live, System Administrator: "home network" → live dashboard + 3 tables, healthy-network answer (32 s); "how is my computer doing" → live dashboard (2.4 s).

### FIX-0020 — Looks ended at the first unfamiliar command; computer work trickled in confusingly (2026-11-26)
- **Area:** `brain/look_hook.rs` (new), `brain/engines/claude.rs`, `assistant/approval.rs`, `assistant/turn.rs`; window `stage/activity.ts`, `ActivityPanel.tsx`, `dashboard/mood.ts`, `conversation/useAssistant.ts`, `ConversationDock.tsx`
- **Symptom:** (founder screenshots, 0.9.0) "which devices are on my network" ended in "I stopped"; while it worked, two identical empty live panels appeared, every step read "Working on your computer", the line under the reply showed the raw command ("Bash: ping -c 2…"), the reply said "I'll take a look… I'm looking… now", and "reached level 4!" replaced the answer.
- **Root cause:** the read-only guard could only kill the engine (no way to refuse one call); the look's second engine call streamed its own reply and panels on top of the plan call's; the step narrator knew no network tools; the phase line printed the step text as-is; the level-up was announced as a new exchange, and the compact dock shows only the last one.
- **Fix:** Keeper runs itself as a Claude Code PreToolUse hook during looks (`keeper --look-guard`): a refused call is denied with its reason and the engine carries on; the stream checks each refused call came back denied and stops the run if not (backstop). A look keeps the plan's opening line and shows only steps until the answer is done; computer work holds its panels until the finished answer. Network and system tools are narrated by what they find out, chains as "X and Y", repeats grouped (× n), the status line in words only. A level-up is a note under the answer.
- **Guard:** `look_hook` tests (reads pass, writes denied with the mark, bad input denied, backstop trips only when a refused call ran); `activity.test.ts` (network narration, no command in the status line, grouping).
- **Evidence:** live, System Administrator, 0 guard stops: "which devices are on my network" → 2 tables + live, found 5 Tailscale devices (35 s); "show me my home network" → live, 2 tables, diagram (28 s). Earlier experiment: a hook-denied `touch` never created its file and the run continued.

### FIX-0021 — A forgotten fact survived in the action log; personal facts filed as "general" were lost in other modes (2026-11-26)
- **Area:** `assistant/turn.rs` (`stored_outcome`), `memory/records.rs` (`WORK`, `learned_in`, `belongs_in`), `brain/prompt.rs`
- **Symptom:** (memory bench) after "forget my bench test cat", a memory-lookup Action record still held "Your bench test cat is called Biscuit Moon"; in Tutor mode the keeper did not know the cat's name the Assistant had learned.
- **Root cause:** the ask-memory skill's answer (quoting facts) was stored whole as the Action's outcome; facts in every category except a fixed personal list were tagged with the mode they were learned in, and "general" (pets, misc personal facts) was not on the list.
- **Fix:** an ask-memory action keeps only its heading ("What I learned recently (6 found)"); only "work" facts belong to one mode, everything else the person tells is personal and recalled in every mode (also older facts tagged before); the prompt names "work" as the one per-mode category.
- **Guard:** `stored_outcome_tests`, records tests (personal in every mode, work notes in their mode).
- **Evidence:** live, test copy: remember 2.7 s, recall new chat 1.4 s, recall in Tutor 2.9 s (was "I do not have it"), forget 3.3 s; afterwards the DKG holds the words only in the conversation's own turns (deleted with the chat).

### FIX-0022 — Test copies of Keeper wrote into the real home and kit graphs (2026-11-26)
- **Area:** `keepers/mod.rs` (`install_base`), `keepers/kit/inventory.rs` (`graph_id`)
- **Symptom:** found while building the one-graph move: a test copy (`KEEPER_HOME=misc/bench-home`) derives the home graph id from the home folder and computer name, so it would have moved bench data into the founder's real graph; the kit graph id already did this (bench souls/modes went to the real `keeper-kit-…`, which held 0 assets when checked).
- **Root cause:** graph ids were derived from the computer account only, ignoring the test copy's own folder.
- **Fix:** `install_base()` uses `KEEPER_HOME` when set (a test copy gets its own home graph); real installs are unchanged (same id).
- **Guard:** the live relocation test and the bench run against `umoja-desk-09ec185b58` (the test copy's home), never the real one.
- **Evidence:** bench move: 620 assets into `umoja-desk-09ec185b58/keeper-bench`, verified; the real `umoja-desk-176b503b62` untouched (88 assets).

### FIX-0023 — A malformed or cut-off answer lost every panel; "make a folder in /tmp" skipped the plan (2026-11-26)
- **Area:** `brain/prompt.rs` (`read`, `from_value`, `salvage`), `assistant/intent.rs`, `assistant/approval.rs` (LOOKING)
- **Symptom:** (scenario bench round 3) a research follow-up showed raw JSON and no panels after 57 s; "Make a folder called keeper-bench-fix in /tmp" went to the quick model, which claimed a skill it lacks and offered no plan (nothing was created); "how much storage do I have left" took 101 s.
- **Root cause:** the answer was parsed all-or-nothing into `Thought` (one field of the wrong shape, or a cut-off end, discarded everything); "make" was not an action word and absolute paths (`/tmp`) were not seen as computer work; the look rule still allowed du over the whole home folder.
- **Fix:** answers are read field by field (bad fields dropped), and JSON that does not parse is salvaged (reply + every complete panel via the panel stream); "make" counts with a computer thing named (never "make a cake for my sister"), absolute paths count; free space is `df -h /` alone, du only for named folders when asked.
- **Guard:** `a_bad_field_or_a_cut_off_answer_keeps_the_reply_and_panels`; intent tests (make-folder and /Applications recognised, the cake and "and/or" not).
- **Evidence:** bench rerun 9/9 kinds, judge 4.33: research follow-up 4 panels; folder -> approval plan (22 s); storage 31 s (was 101 s); memory turns 2.0 / 2.2 / 5.4 s.

### FIX-0024 — Settings buttons were squeezed flat, Memory tab names overflowed, installer steps ran off the window (2026-11-26)
- **Area:** `src/dashboard/dashboard.css`, `src/installer/installer.css`, every stylesheet (spacing).
- **Symptom:** In Settings, "Soul and modes are in the Studio" and "Open the Studio" were drawn about 18px tall with their text spilling out. In the Memory drawer the "Conversations" tab name ran into "Knowledge". The installer's sixth step name was cut off at the window's edge. Spacing and text sizes differed from screen to screen (27 text sizes, 30 spacing values).
- **Root cause:** The settings sheet is a scrolling flex column, and its children were allowed to shrink (a button shrinks to its text height). Six tabs shared the drawer's width in equal parts with no room for the longest name. Six step names were shown in half a window. Lengths were written by hand in each stylesheet, with no scale.
- **Fix:** Sheet children never shrink (`.sheet > * { flex-shrink: 0 }`); tabs size to their names and scroll; only the current step is named. One spacing scale (`--space-*`, a 4px grid), one type scale (`--text-*`) and three control heights in `kernel/tokens.css`, and every stylesheet moved onto them.
- **Guard:** `structure.test.ts` "spacing and type": a gap, padding, margin or font size outside the scale fails the suite (proved by adding `padding: 7px 10px; font-size: 13.5px`, which failed, then removing it).
- **Evidence:** `scripts/check.sh`: 251 window tests and 145 core tests pass; `vite build` succeeds; before/after screenshots of Studio, dashboard, Settings, Memory and the installer at 1280x820 and 900x620 (`misc/studio-preview/before`, `after`).

### FIX-0025 — The first panel on a network question showed two numbers and explained nothing (2026-11-26)
- **Area:** `src/stage/panels/LivePanel.tsx`, `src/stage/live-net.ts`, `src-tauri/src/system/mod.rs`, `src-tauri/src/assistant/approval.rs`.
- **Symptom:** (founder screenshot, 0.10.0) "What is going on with my computer network?" opened a card titled "Your computer, live" holding only "↓ 15 KB/s ↑ 24 KB/s" and a small line, in a mostly empty box; the useful panels arrived later.
- **Root cause:** the live dashboard's network part was written as one row inside the whole-computer dashboard (beside gauges and apps). Shown alone it had no words for what the speeds mean, no context (is this Mac even on a network), and the general title.
- **Fix:** the network part is its own section: a reading in words ("Connected and quiet. Almost nothing is moving: only small background check-ins."), speed in and out each with its own history and the last minute's peak, this Mac's address and the totals since it started (new fields on the live reading, from the interfaces that hold a real address). No address reads "Not on a network" with what to check. A dashboard of one thing is named for it ("Your network, right now").
- **Guard:** `live-net.test.ts` (every level of traffic is named and explained; no address means offline whatever the counters say); `a_live_reading_has_memory_and_a_disk` (the address is empty or a real IPv4; loopback and self-assigned addresses do not count).
- **Evidence:** `scripts/check.sh` green; preview screenshot of the panel alone at 900 px.

### FIX-0026 — After the move to sub-graphs the Studio said "Your memory node isn't answering" and the level could not be read (2026-11-26)
- **Area:** `src-tauri/src/memory/mod.rs` and every caller: `keepers/kit/levels.rs`, `memory/panel_events.rs`, `memory/pinned_scenes.rs`, `memory/scene_cache.rs`, `memory/routines.rs`, `keepers/kit/seasons.rs`.
- **Symptom:** (founder screenshot, 0.10.0, the first version that moved real memory into its sub-graph) the Studio opened with "The memory node did not answer: Your memory node isn't answering, so the level can't be read right now." The node was running and answering.
- **Root cause:** `Memory::graph()` returned the hot-memory KEY (`graph/sub`), and six places passed it to the node as the graph to read (`client.query(memory.graph(), …)`), where a `&str` silently becomes a whole-graph place. Before the move the key equalled the graph id, so it worked. After it, the node was asked for a context graph called `umoja-desk-…/keeper-1`: it looked that name up as a registered chain name and answered 503 when the chain was not reachable (node log 16:34:02: "read authority unavailable … chain-name-binding-unavailable", four times: the level's four counts), or zero rows when it was. So the level was unreadable or 0, and pins, quiz streaks, the scene cache, routines and season progress read nothing. The live tests all ran on whole scratch graphs, never in a sub-graph, so none saw it.
- **Fix:** the key is `hot_key()` (a label for caches and for showing); the address is `Memory::place()`; every node read, write and erase uses `place()`. Class, not instance: all six callers changed in one pass.
- **Guard:** `structure.test.ts` "the node is always addressed by place(), never by the cache key"; the routines and season live tests now run in a SUB-GRAPH and read the level, pins and counts there.
- **Evidence:** live tests green in a sub-graph on this Mac's node; read-only on the real graph: the corrected address returns 42 turns, 16 lessons and 15 actions for keeper-1 in about 10 ms, the old one returns 0 or 503.

### FIX-0027 — An independent review of 0.10 to 0.11.1 found data-loss, security and child-profile holes (2026-11-26)
- **Area:** reminders, memory replacement, backup restore, dropped files and copied text, the child profile, the Studio, routines, timers. Found by a separate read-only review of the 9,600 lines added since 0.9.1.
- **Symptom / root cause, each:**
  - Reminders: the reload read the 50 OLDEST reminders, and past occurrences are kept, so after about 50 days nothing was scheduled; a repeating reminder missed by more than a day never came back.
  - Replacement: the "one at a time" rule was a bare prefix match, so "You moved to the night shift" erased your address and "Your car is in the shop" erased "Your car is a blue Corolla", for good.
  - Restore: every install's first keeper is keeper-1, so another Mac's keeper-1 was merged into this one's and its profile dropped.
  - Material fence: a fixed "=====" fence was closed by any heading underline in a document, and a turn about a dropped file still ran the mind's forget and skill requests.
  - Dropped files: Keeper's own folder (API keys) was readable, a device such as /dev/zero was accepted, and web pages went through a converter that could fetch what they point to.
  - Child profile: an edited Tutor (which could carry the web) was used; modes and souls could still be edited; deleting one file turned it off; a running phone link stayed on; touch lines written for an adult could be spoken; copied-text requests carried no child rules.
  - Studio: the draft was never matched to what the core kept (sorted, lower case), so it saved every 0.7 s for ever; a failed save retried for ever; a change made during a save was lost on Done.
  - Also: "save that as a PDF" became a routine; replacing a routine could lose it; timers paused while the Mac slept; the backup listing could truncate silently; outbox lines from before the move could strand; a touch-line refill could block for ever; a phone could read the Mac's clipboard; a slow chat list could land on another keeper.
- **Fix:** reminders read newest first and every repeating one comes round however long Keeper was closed; automatic replacement only for certain cases (name, address, phone, email, birthday, a favourite, "you live in <Place>"), the broad guess only SUGGESTS ("tidy my memory"); a keeper from another computer is restored as a new keeper; a random fence per turn and no forget or skills on material turns; regular files only, never Keeper's or the node's folders, web pages read as text; the built-in modes only and no editing on a child profile, the lock kept twice, the phone link stopped, pools per profile, child rules on copied text; the Studio takes the saved values, does not retry a failed draft, and Done sends the latest; "routine" required to save one; routine replace through the outbox; timers count the wall clock; listing filtered by place and refused at the limit; outbox flushed before the move; refill marks only when it will run; phone clipboard requests refused; stale chat lists dropped.
- **Guard:** tests in `memory/meaning.rs` (the review's sentences replace nothing), `assistant/attach.rs` (a fresh tag, only the real end closes it, /dev/zero refused, tags stripped), `backup/mod.rs` (another computer's keeper-1 gets its own id, the same backup twice lands once), `assistant/mod.rs` (a child's chats use built-in modes without tools), `fastlane/routines.rs` ("save that as a PDF" is not a routine), `skills/reminder_actions.rs`.
- **Evidence:** `scripts/check.sh` green; `scripts/proof.sh` and the end-to-end smoke green.

### FIX-0028 — The God Keeper's glow washed out its engraving, plates and robe folds; a flare could white out the frame (2026-11-27)
- **Area:** `src/character/skins/god/god-skin.ts`, `parts/divine-finish.ts`, `parts/rarity-flourish.ts`, new `parts/divine-light.ts`.
- **Symptom:** On the celestial stage (and wearing a glowing set on any stage) the robe bloomed to a white blob and the gold mask, armour plates and folds disappeared; the crown flare stacked with "got it" could flood the frame white.
- **Root cause:** the body's own lit surfaces (ivory robe, polished gold, iridescent armour, plus each worn piece's tier glow and the chest lamp) went above the bloom pass's luminance threshold (1.05), so the bloom treated the whole body as a light; every flare multiplied the body lights with no ceiling (up to 4.7x).
- **Fix:** a soft ceiling on every God surface and every divinely finished item (`divine-light.ts`: luminance rolls off toward 0.96, below the threshold, keeping order and mid-tones), with the radiance moved to a fresnel rim added after the ceiling; the robe a shade under white; a restrained tier keeps half its flare and 70% of its sparkle; the body's lights take at most 1.8x of any flare (`BODY_FLARE_CAP`), so a flare is a burst of rays and halo.
- **Guard:** `parts/divine-light.test.ts` (the ceiling never reaches the bloom threshold, keeps order, a lit/half-lit fold keeps a real step; the patch lands after lighting, before output); `set-glow.test.ts` still green.
- **Evidence:** 471/471 TS tests; before/after shots in `misc/studio-preview/lineup/looks-*-god*.png` (default, celestial, close, regalia set, stacked flare).

### FIX-0029 — A level-up of several levels at once named only the last level's set progress (2026-11-27)
- **Area:** `src/studio/SetProgressToasts.tsx`, `src/studio/useLevelUp.ts`, `keepers/kit/levels.rs` (the level-up event).
- **Symptom:** after a jump of several levels (a long focus session, a burst of quizzes) the corner note counted only the pieces opened by the final level: from level 3 to 10, "Island Linen: every piece ready" never showed.
- **Root cause:** the window computed the notes from `level - 1` to `level`; the event did not carry the level the keeper came from, though the core knew it (`record_level`).
- **Fix:** the event carries `from` (`levels::level_up_event`); the window reads it through `levelBefore` (an older core without it still means one level).
- **Guard:** `levels.rs` test `a_jump_of_several_levels_says_where_it_came_from_and_opens_everything_between`; `set-progress.test.ts` "a jump of several levels counts every piece opened on the way".
- **Evidence:** cargo test (226 passed), node tests 462 passed.

### FIX-0030 — Outfit changes made by hand in a mode with a loadout were lost on the next mode change (2026-11-27)
- **Area:** `keepers/kit/loadout.rs`, `keepers/loadout_commands.rs`, `kernel/settings.rs` (`ModeOutfits`).
- **Symptom:** in a mode tied to a set the person swapped a piece or added one; after visiting another mode and coming back, the keeper was dressed from the set again and the change was gone.
- **Root cause:** a loadout was only "mode → set"; nothing remembered what was worn in that mode, so every arrival re-dressed from the set.
- **Fix:** changes made while in mode X belong to X: the profile keeps `modeOutfits` (the mode dressed for, and the outfit last worn in each loadout mode); leaving X saves what is worn as X's outfit, coming back puts it on (`loadout::change_mode`). The everyday outfit is untouched; tying another set to X forgets X's outfit; a remembered outfit that no longer fits is dropped. Pieces a set puts on that are already worn keep their colour.
- **Guard:** `loadout.rs` tests `changes_made_by_hand_in_a_loadout_mode_are_that_modes_and_come_back_with_it`, `a_set_piece_already_worn_keeps_its_colour`, `an_older_profile_has_no_mode_outfits_and_an_empty_one_is_not_written`.
- **Evidence:** cargo test (226 passed).

### FIX-0031 — The man's face: a bulbous nose, a mouth that read odd, and a gap in the beard (2026-11-27)
- **Area:** `src/character/skins/human/` (`human-face.ts` nose, `human-mouth.ts` lips, `human-beard.ts` beard, `human-hair.ts`, `human-shape.ts` `MAN_NOSE`)
- **Symptom:** close up, the man's nose was a cluster of round blobs; his mouth showed two dark brackets above a half ring that hung below the lips (deep as a horseshoe at a full smile, cutting into the beard); bare skin ran between the moustache and the chin at the mouth's corners.
- **Root cause:** one shared button nose for every human frame; the smile line was a half torus up to 0.9 of its radius deep, wider than the lips; the beard was three separate pieces (chin cap, stippled band, torus moustache) with nothing joining them beside the mouth.
- **Fix:** a nose shape per frame (the man's slimmer, longer bridge, smaller tip, tucked wings; the woman and the God Keeper keep theirs); the mouth moved to `human-mouth.ts` with a fine seam only as wide as the lips whose smile depth stays inside them and an upper lip that rises out of the skin; the beard is one shell over a per-vertex region (moustache, mouth corners, chin, jaw, sideburns; lips bare) with a noise edge, crisp at the moustache and feathered up the cheeks.
- **Guard:** `human-beard.test.ts` (no bare point beside the mouth from moustache to chin; lips, nose, eyes and cheekbones bare; the cheek edge feathers). The nose and mouth have no numeric guard (taste, proven by eye): before/after shots in `misc/studio-preview/lineup/faces-man-*.png`.
- **Evidence:** window tests 468/468, `tsc` clean; shots compared side by side with the woman.

### FIX-0032 — The keeper said "Switching to Tutor mode" again on the next message (2026-11-27)
- **Area:** `src/conversation/useAssistant.ts` (the chat's mode), `src-tauri/src/assistant/source.rs` (the mode handoff), `kernel/events.rs` `MODE_SWITCHED`
- **Symptom:** asked about algebra in System Administrator mode, the keeper answered "Switching to Tutor mode for this." and taught; the mode picker still said System Administrator for the whole answer, and the next message switched to Tutor again.
- **Root cause:** the window moved the chat to the new mode only when the whole turn returned, and only through React state. A message sent while the answer was still coming was queued, and the queue ran it straight after the turn returned, before React re-rendered: `modeRef` still held the old mode, so the core was asked in System Administrator mode again.
- **Fix:** the core emits `assistant://mode-switched` the moment it decides to answer in another mode (the picker follows at once); every change of the chat's mode goes through `follow()`, which updates the ref immediately as well as the state.
- **Guard:** none automatic: the race lives in a React hook and this repo's window tests are node tests with no React renderer. The ref-and-state helper is the single path (`setMode` is no longer exported raw), and the comment on `follow()` names why.
- **Evidence:** `scripts/check.sh` (below in the commit).

### FIX-0033 — A lesson replayed from memory said "Switching to Tutor mode for this." (2026-11-27)
- **Area:** `src-tauri/src/memory/scene_cache.rs` (`CachedScene::replay_reply`), `src-tauri/src/assistant/source.rs` (the scene cache hit). Follows FIX-0032.
- **Symptom:** in the bench, the "lesson", "lesson-again" and "follow-up" turns answered from the cache all opened with "Switching to Tutor mode for this." while the turn returned `switched: None`: the reply announced a switch that did not happen.
- **Root cause:** the switch line was stripped only when a scene was SAVED (`without_switch` in `CachedScene::new`); scenes kept before that change still carried it, and the cache hit used `scene.reply` as stored.
- **Fix:** the replay reads `replay_reply()`, which strips the line on the way out as well, so no replay ever claims a switch whatever was stored.
- **Guard:** `scene_cache.rs` test `an_old_kept_scene_replays_without_the_switch` (a scene built with the old line, bypassing the save-side cleaning).
- **Evidence:** `cargo test --lib`: 245 passed, 0 failed.

### FIX-0034 — The keeper switched modes to answer a one-line fact (2026-11-27)
- **Area:** `src-tauri/src/keepers/kit/roles.rs` (`mode_rule`), new `src-tauri/src/assistant/handoff.rs`, `src-tauri/src/assistant/source.rs` (`find`).
- **Symptom:** in System Administrator mode, "What's the capital of Japan?" answered "Switching to Assistant mode for this. The capital of Japan is Tokyo." and moved the chat; "I want to run a marathon this spring, any tips?" switched too.
- **Root cause:** the mode rule allowed only greetings and small talk outside the mode's scope, so any question in another mode's scope (the Assistant's scope names "quick questions") was a switch; and the core announced and moved the chat for every switch the mind asked for.
- **Fix:** the rule now keeps a quick question answerable in a line or two with no tools in the current mode, and reserves switching for real work (a lesson, research with sources, the computer). Deterministic guard in `handoff`: a short conversational question asked of a talking mode (no web, no computer, never the Tutor) only BORROWS that mode: no announcement, the chat stays; if the borrowed answer turns out to be real work (panels, a skill, a long answer) it is announced as a switch after all. The first answer's own "Switching to …" words are held back (`HoldSwitchLine`) and `find` says the line itself only when it really switches. A lesson request in System Administrator still switches to the Tutor.
- **Guard:** `handoff.rs` tests `quick_questions_borrow_quietly_and_lessons_switch` (the two bench questions, a lesson, homework, research, tidying files), `panels_or_skills_make_it_real_work`, `a_switch_line_is_held_and_other_words_pass`; `roles.rs` test `the_mode_rule_keeps_quick_questions_here`.
- **Evidence:** `cargo test --lib`: 245 passed, 0 failed.

### FIX-0035 — A storage question repeated the same free-space figure in four panels (2026-11-27)
- **Area:** `src-tauri/src/stage/mod.rs` (`RULES`), `src-tauri/src/assistant/approval.rs` (`LOOKING`), `roles.rs` (System Administrator brief), new `src-tauri/src/stage/echo.rs`, `src-tauri/src/assistant/turn.rs`.
- **Symptom:** "How much storage do I have left?" showed the reply, a text panel, a table, a chart and the live panel, each giving the same free-space number.
- **Root cause:** the Stage rules asked for a text panel FIRST whenever numbers or a status were shown, and nothing limited a simple status answer, so the mind restated one figure in every kind it could.
- **Fix:** the rules say no panel only repeats the reply, each figure appears in one panel, and a simple status question gets one live panel plus at most one supporting panel (the same line in the look note and the System Administrator brief). Deterministically, `stage::without_echoes` drops a text panel (no bullets) whose words are nearly all in the reply. Computer-work panels still arrive together (the turn's panel hold is untouched).
- **Guard:** `echo.rs` tests `a_text_panel_that_restates_the_reply_is_dropped`, `a_text_panel_that_adds_something_stays`.
- **Evidence:** `cargo test --lib`: 245 passed, 0 failed.

### FIX-0036 — The setup step bar's "Welcome" ran into the "2" on a 1024 px window (2026-11-27)
- **Area:** `src/installer/installer.css` (`.stepper`).
- **Symptom:** on the VM's ~1024 px display the first step's name showed as "Welc" overlapping the second step's dot.
- **Root cause:** all six steps shared the row equally (`flex: 1; min-width: 0`), so the named step got a sixth of ~400 px, narrower than its dot plus "Welcome", and the unclipped name overflowed into its neighbour.
- **Fix:** the named step never shrinks below its dot and name (`flex: 1 0 auto`, at most half the row) and the name can only ellipsize; the other steps share what is left.
- **Guard:** `steps.test.ts` "the named step in the step bar never shrinks under its name" (reads the stylesheet); before/after shots at 1024 and 1440 in `misc/studio-preview/lineup/fixes-*.png`.
- **Evidence:** node tests 591 passed.

### FIX-0037 — A chart's unit was cut inside its brackets ("% absorbed (") (2026-11-27)
- **Area:** `src-tauri/src/stage/cap.rs` (`clip_unit`), `stage/mod.rs` (chart kind in `RULES`).
- **Symptom:** a chart showed "% absorbed (" after every value.
- **Root cause:** the unit was cut at 12 characters wherever that fell; "% absorbed (per dose)" lost everything after the open bracket.
- **Fix:** a cut that leaves a bracket open ends before the bracket ("% absorbed"); the rules ask for a short unit (%, GB, kg).
- **Guard:** `cap.rs` test `a_chart_unit_is_never_cut_inside_brackets`.
- **Evidence:** `cargo test --lib`: 245 passed, 0 failed.

### FIX-0038 — Stop left the command the keeper was running alive (2026-11-27)
- **Area:** `src-tauri/src/brain/engines/cli.rs` (`spawn`, `drive`), `brain/engines/control.rs`, `platform::signal_group`
- **Symptom:** found while building pause: pressing Stop (or a time-out) ended Claude Code, but a command it had started through its Bash tool (a long `find`, a `sleep`, a script) kept running as an orphan.
- **Root cause:** `kill_on_drop` kills only the direct child; the engine's own children were in Keeper's process group and nothing ever signalled them.
- **Fix:** every engine is spawned as the leader of its own process group (`process_group(0)`); a run that ends by Stop, Change course or time-out has its whole group continued (in case it was paused) and asked to end (SIGTERM) before the engine is killed.
- **Guard:** `brain::engines::cli::tests::a_real_run_pauses_resumes_and_stops_while_paused` starts a real `sh` that runs `sleep 30`, pauses, stops, and checks both the engine and the command are gone (fails with the group signal removed: "the command it ran is gone (state S)").
- **Evidence:** `cargo test --lib` in the commit.

### FIX-0039 — A reminder was said twice, and "what reminders do I have" contradicted itself (2026-11-27)
- **Area:** `src-tauri/src/assistant/compose.rs` (`compose_reply`, moved out of `turn.rs`), `sdk/mod.rs` (`Done::answer`, `Outcome.answers`), `sdk/packs/core.rs`, `sdk/packs/personal.rs`
- **Symptom:** in Assistant mode, "Remind me tomorrow at 9am to call the dentist" answered "I will remind you tomorrow, Saturday at 9am, to call the dentist. I'll remind you to call the dentist at 9:00 AM. It's in your memory graph."; "What reminders do I have?" answered "I'll check your upcoming reminders now. The dentist reminder from this chat is one I need to confirm. Reminders still ahead (1 found): call …".
- **Root cause:** the mind writes its reply BEFORE the abilities run, and `compose_reply` always kept the whole reply and appended each ability's sentence unless the reply contained that sentence word for word. A paraphrase of the same outcome was said twice; a question's answer followed the mind's guess at it.
- **Fix:** two general rules in `compose_reply`: (1) an ability that answers a question returns `Done::answer` (ask-memory, recall-actions, find-contact, list-reminders, upcoming): the mind's reply is dropped, the answer said; (2) a sentence of the reply that mostly repeats a successful ability's sentence (two or more of its topic words, and at least half, are in it) is dropped. A failed ability never replaces the reply. `remind` now names the day ("tomorrow at 9:00 AM"), and "what reminders do I have" goes to the new `list-reminders` ability (instant phrasing in `fastlane`, the catalog question removed from ask-memory's how line).
- **Guard:** `assistant/compose.rs` tests `what_an_ability_already_says_is_said_once`, `an_answer_replaces_the_minds_guess`, `skill_outcomes_are_always_told`; `fastlane` test `reminder_and_tomorrow_phrasings_ask_the_agenda`.
- **Evidence:** cargo test (see commit), window tests 592/592.

### FIX-0040 — "Show me a video on how to tie a tie" answered with a YouTube search page, not a video (2026-11-27)
- **Area:** `src-tauri/src/sdk/packs/video/` (new `find-video`), `stage/mod.rs` `RULES`, `src/stage/panels/MediaPanel.tsx`
- **Symptom:** the 0.17 test pass: "Show me a video on how to tie a tie" gave a `web` panel opening a YouTube search ("I can't vouch for one specific video link"); "Play a short video about how volcanoes erupt" gave a `media` panel holding a search address, which the media panel cannot play.
- **Root cause:** a mind cannot know a real video address, and nothing in Keeper could look one up: the only guidance was "something to watch → media", so a careful mind fell back to search links.
- **Fix:** `find-video` asks YouTube for exactly the person's words (HTTPS, no cookies, 6 s), reads the results page's embedded data with a pure parser, picks an ordinary video (no live streams or Shorts unless nothing else; under six minutes first when "short") and shows it playing in place with two alternatives. `RULES` and the ability's own line tell every mind to use it, never a search link or a guessed address; every built-in mode lists it. The search page is shown only when nothing on it can be read.
- **Guard:** `youtube.rs` tests on a saved, trimmed results page (`testdata/youtube-search-tie.html`: a live stream, a Short, a Shorts shelf, five videos), query cleaning, the pick; `registry` test keeps the three new names; `cap` test for media panels (web or local, choices filtered). Live: `cargo test live_youtube -- --ignored --nocapture`.
- **Evidence:** live search from this Mac: tie → "How to Tie a Four-In-Hand Knot | Men's Fashion" (Howcast, 1:24); volcanoes (short) → "Volcanic eruption explained" (TED-Ed, 5:34).

### FIX-0041 — What's new showed half of each item, with ** marks as text (2026-11-28)
- **Area:** `src-tauri/src/updater/whats_new.rs` (`entries`), `src/dashboard/WhatsNew.tsx`, new `src/dashboard/whats-new-text.ts`
- **Symptom:** in the test VM after installing 0.17.0, every Added item ended mid-sentence ("Ask a keeper to change a text file ("fix the spelling in") and began "**Edit in Keeper, then save.**" with the asterisks shown.
- **Root cause:** the parser took only lines starting "- ", so a bullet wrapped onto indented lines lost its rest; the window printed the changelog's markdown bold as plain text.
- **Fix:** indented continuation lines are joined onto their bullet; the window splits `**bold**` into a bold run.
- **Guard:** `whats_new.rs` test `a_wrapped_bullet_is_read_whole`; `whats-new-text.test.ts`.
- **Evidence:** check.sh in the commit.

### FIX-0042 — On a 1024 x 768 screen the window opened past the left edge (2026-11-28)
- **Area:** new `src-tauri/src/kernel/window_fit.rs`, `lib.rs` setup
- **Symptom:** in the test VM the window's left side (the Keeper logo panel, the start of the What's new sheet) was off screen.
- **Root cause:** the window is designed at 1280 x 820 and `center: true` cannot fit a window wider than the screen.
- **Fix:** at launch the main window shrinks to the screen's room (minus the menu bar and Dock), never below 900 x 620, and is centred.
- **Guard:** `window_fit.rs` test `a_small_screen_gets_a_window_that_fits_and_a_big_one_keeps_the_design`.
- **Evidence:** check.sh in the commit; seen again in the VM after the next build.

### FIX-0043 — A Mac change timed out while macOS was still asking for permission (2026-11-28)
- **Area:** `src-tauri/src/platform/controls_macos.rs` (`MAY_ASK`)
- **Symptom:** in the test VM, "dark mode on" answered "Keeper may need permission…" after 10 s while the "control System Events" dialog was still on screen; the dialog then vanished and macOS treated it as refused.
- **Root cause:** every control call shared a 10 s limit, too short for a person to read and answer a permission dialog.
- **Fix:** calls that can make macOS ask first (AppleScript to another app, lock, screenshot) get 90 s; plain calls keep 10 s.
- **Guard:** none automatic (a timing of a system dialog); the limit is named and explained beside the constant.
- **Evidence:** seen in the VM; check.sh in the commit.

### FIX-0044 — YouTube videos would not play inside Keeper (Error 153) (2026-11-28)
- **Area:** new `src-tauri/src/stage/player.rs`, `src/stage/media.ts` (`playingEmbed`), `src/stage/panels/MediaPanel.tsx`, `tauri.conf.json` (`frame-src`)
- **Symptom:** pressing Play on a found video showed "Video player configuration error, Error 153" in the panel (also when the embed is opened as a page on its own).
- **Root cause:** YouTube's embedded player now requires the address of the page it is embedded in; Keeper's window has an app address (`tauri://`) that is never sent.
- **Fix:** a small loopback server (127.0.0.1, random port) serves a one-line page that embeds the privacy-enhanced player; the panel loads that page, so YouTube sees a normal address. It answers only `/youtube/<valid id>`.
- **Guard:** `player.rs` tests (only a valid id gets a page; loopback only); `media.test.ts` (the panel only ever loads the loopback player).
- **Evidence:** check.sh in the commit; proven in the VM after the rebuild.

### FIX-0045 — An agenda's Delete button covered the reminder's words (2026-11-28)
- **Area:** `src/stage/panels-work.css` (agenda row), `src/stage/Stage.tsx` (a lone panel is wide), `src/stage/stage.css` (the stage heading)
- **Symptom:** on a 1024-px screen "stretch" ran under its Delete button, "call the plumber" broke one word per line, and the card used half the Stage with the rest empty; a long scene title made "Biscuit is showing you" stack in four lines.
- **Root cause:** Delete was absolutely positioned over a narrow card; a single panel kept its half-width column; the heading's eyebrow could shrink.
- **Fix:** Delete is its own column beside the entry; a panel shown alone takes the full width; the eyebrow keeps one line and the scene title gives way.
- **Guard:** visual, proven by VM screenshots before and after (`misc/studio-preview/lineup/vm-*`).
- **Evidence:** the VM pass.

### FIX-0046 — The set-progress notes covered Send and the microphone (2026-11-28)
- **Area:** `src/dashboard/dashboard.css` (`.set-toasts`)
- **Symptom:** "Deep Space: 1 of 5 ready" sat over the message box's buttons.
- **Fix:** the notes sit above the message row, bottom right.
- **Guard:** visual (VM screenshot).

### FIX-0047 — The draft's Save row was half under the scene strip (2026-11-28)
- **Area:** `src/stage/panels-draft.css`, `src/stage/panels/registry.tsx` (draft help line)
- **Symptom:** on a 768-px screen Throw away / Change something / Save were cut by the strip; after saving, the card still said "Nothing is saved until you press Save."
- **Fix:** the button row sticks to the bottom while the changes scroll, the changes list is capped at 38% of the window height, and the help line no longer claims nothing is saved.
- **Guard:** `registry.test.ts` (help line rules); visual in the VM.

### FIX-0048 — "500 ml is 2.113 cup" (2026-11-28)
- **Area:** `src-tauri/src/sdk/packs/everyday/` (`counted_unit`, the cups unit)
- **Fix:** word units are counted (cup / cups, day / days…); symbols never change.
- **Guard:** test `word_units_are_counted_and_symbols_never_change`.

### FIX-0049 — "Added Dentist to your Calendar calendar" (2026-11-28)
- **Area:** `src-tauri/src/sdk/packs/personal.rs` (`added_words`)
- **Fix:** the default calendar is "your calendar".
- **Guard:** test `the_default_calendar_is_just_your_calendar`.

### FIX-0050 — "What's on today" said "Nothing on your calendar" when it could not read it (2026-11-28)
- **Area:** `src-tauri/src/sdk/packs/calendar/mod.rs` (`read_events`)
- **Symptom:** with the calendar permission dialog unanswered, the answer came after 120 s as "Nothing on your calendar or reminders today."
- **Fix:** asked and still unanswered says so: answer the question macOS is showing, then ask again.
- **Guard:** none automatic (needs the system dialog); the case is a named match arm with the reason.

### FIX-0051 — "Find my notes" found nothing on a Mac with Spotlight off (2026-11-28)
- **Area:** `src-tauri/src/pim/files.rs` (`find`, `walk_where`, `name_matches`)
- **Symptom:** the test VM has Spotlight indexing off; `~/Documents/notes.txt` was not found.
- **Fix:** when Spotlight finds nothing, Desktop, Documents and Downloads are walked by name (bounded, never inside a git working tree) before saying so; the recent-files walk shares the same walker.
- **Guard:** `files_tests.rs` test `a_name_holds_every_word_asked_for`. Sibling fixed the same day: `of_type` (find my movies) also walked only when Spotlight failed, not when it found nothing.

### FIX-0052 — "Find my movies" looked for files named "movies" (2026-11-28)
- **Area:** `src-tauri/src/sdk/packs/files/find.rs` (`find_words`), `sdk/packs/video/mod.rs` (`find-movies` instant phrasings, `is_movies_word`)
- **Symptom:** in the VM, "find my movies" answered "I couldn't find anything called movies on this computer" though a movie was in ~/Movies.
- **Root cause:** the file search's "find my X" phrasing caught it before the movies ability, which had no phrasings of its own.
- **Fix:** find-movies answers "find/list/play my movies|videos|films" at once; the file search leaves those words to it ("show me my videos" still opens the Movies folder view).
- **Guard:** `instant_tests.rs` rows for "find my movies", "find my videos", "show me my videos".

### FIX-0053 — The built-in mind opened "a video on how to tie a tie" as an app, and could not do what Keeper can (2026-11-28)
- **Area:** `src-tauri/src/brain/reflex.rs`; the phrasings of every everyday ability (`sdk/packs/reminders/words.rs`, `desktop/words.rs`, `computer/{look,open,change}_words.rs`, `everyday/words.rs`, `video/words.rs`, `core.rs`); new `health` ability (`core.rs` over `health::all`); `platform::app_installed`.
- **Symptom:** on a fresh Mac with the built-in mind, System Administrator mode: "Show me a video on how to tie a tie" → "I couldn't find an app called a video on how to tie a tie"; "Remind me in 10 minutes to stretch", "Turn on dark mode", "Keep my Mac awake for an hour", "Take a screenshot", "Is everything working?" → the built-in mind's refusal; "What time is it in Tokyo?" → the local time; "My name is Amos and I love cricket" → the name "Amos and I love cricket".
- **Root cause:** the built-in mind kept its own copies of abilities (`remind`, `open`, `switch_engine`, the list-reminders branch): "show me X" was its open-app rule, its remind rule took the time only at the end, and the abilities that exist (dark mode, keep awake, screenshot, time-in, the health checks) had no words of their own, so with no AI connected nothing could ask for them. The name rule took up to 40 letters and spaces.
- **Fix:** every everyday ability declares conservative whole phrasings (`Instant::Also`) in its own pack, guarded by what it can really do (an installed app, a known time zone, a sum of digits and operators, known units, a clear clock time); a `health` ability shows the Settings checks as a table. Reflex keeps only conversation and memory rules, its time rule no longer answers "time in X", its help says what works with no AI, and a name stops at punctuation or a joining word, with the rest learned when it is a statement. Change abilities still run only at the Mac.
- **Guard:** `sdk/instant_tests.rs` (every new phrasing, near misses that stay with the mind, the inputs read, changes refused from the phone), `reflex::tests::the_built_in_mind_holds_no_ability_rules` (the rule list is pinned; each old ability phrasing is answered by its ability), `a_name_stops_at_a_joining_word_and_the_rest_is_learned_too`, per-pack word tests.

### FIX-0054 — Small things found on the screens in the VM (2026-11-28)
- **Area:** `src/dashboard/TopBar.tsx` + `dashboard.css` (top bar), `src/keepers/keepers.css` (chat list), `src/memory/MemoryDrawer.tsx` (Reminders tab), `src-tauri/src/health/mod.rs` (`counted`)
- **Symptom:** with the Focus timer in the top bar, "Biscuit · Keeper" broke over three lines; long chat titles pushed the chat list sideways (with a white scrollbar); the Reminders tab listed 5:30 PM above 9:00 AM; Settings said "1 things known".
- **Fix:** the brand never wraps and the node pill drops "· working memory" under 1180 px; chat rows can shrink so titles end in "…"; reminders are soonest first; counts say one thing / many things.
- **Guard:** health test `counts_say_one_thing_and_many_things`; the layout ones are visual (VM screenshots).

### FIX-0055 — Inventory opened on items the keeper cannot use (2026-11-28)
- **Area:** `src/studio/inventory-view.ts` (`inventory`, `usable`), `src/studio/InventoryTab.tsx`
- **Symptom:** a level 5 robot's Inventory began with level 15 wings "only for humans" and an item "only for the God Keeper".
- **Fix:** items this keeper can put on now (fits its body, level reached) come first; rarity, worn and name order follow.
- **Guard:** `inventory-view.test.ts` "what the keeper can put on now comes first".

### FIX-0056 — What's new ignored Escape, and typing went to the message box behind it (2026-11-28)
- **Area:** `src/dashboard/WhatsNew.tsx`, `src/keepers/SoulEditor.tsx`, `src/keepers/NewKeeperDialog.tsx`
- **Symptom:** in the VM after updating to 0.18.1, Escape did not close What's new, and words typed while it was open were sent as a message behind it.
- **Root cause:** the dialog had no Escape handler and took no focus, so the message box (autoFocus) kept the keyboard; two other dialogs also lacked Escape (same class).
- **Fix:** What's new closes on Escape (`useEscape`), is `aria-modal` and focuses "Got it"; the soul editor and the new-keeper dialog close on Escape.
- **Guard:** `structure.test.ts` "dialogs: every role=\"dialog\" screen closes on Escape".

### FIX-0057 — The same reminder was set again on a repeated request, and the list mixed "Tomorrow 9:00 AM" with a bare "9:00 AM" (2026-11-28)
- **Area:** `src-tauri/src/sdk/packs/reminders/mod.rs` (`remind`, `is_same`), `src-tauri/src/sdk/agenda.rs` (`rows`)
- **Symptom:** the real-AI scenario round showed four "call the dentist" rows (repeats of one request) and today's row as a bare clock beside "Tomorrow 9:00 AM"; the judge scored both reminder turns 2/5.
- **Root cause:** `remind` wrote every request without looking at the reminders already set; `agenda::rows` labels today's rows with a clock only (right for the "Today" panel) even in a list that runs into other days, and `remind` labelled the new row and the others in two separate lists.
- **Fix:** a reminder with the same words, due within the same minute and repeating the same way is not set again ("You already have that: …"); a list that runs past today names today on its rows ("Today 9:00 AM"); the new reminder and the others are labelled as one list.
- **Guard:** reminders test `the_same_reminder_twice_is_one_reminder`; agenda test `a_list_past_today_names_today_too`.

### FIX-0058 — Keeper's memory node died at every start after an abrupt stop (damaged dashboard database) (2026-11-28)
- **Area:** `src-tauri/src/dkg/node_repair.rs`, `src-tauri/src/dkg/own_node.rs` (`start_and_wait`); found in the VM
- **Symptom:** after the test Mac was stopped abruptly and started again, the Studio said "I couldn't read Biscuit's level. Your memory node is not running" for good; the node's log showed it starting every 3 to 5 seconds (51 starts) and never answering.
- **Root cause:** the node's dashboard database `node-ui.db` was left malformed by the abrupt stop; the DKG node (10.0.26) opens it at start and exits on SQLITE_CORRUPT ("database disk image is malformed" in DashboardDB), its supervisor restarts it, forever. The error goes to the supervisor's lost output, not daemon.log, so nothing said why. Keeper's watchdog kept starting it too.
- **Fix:** before Keeper starts its own node, `node_repair::repair` checks `node-ui.db` with the system `sqlite3` (`PRAGMA quick_check`); when damaged it renames it and its -wal/-shm aside (`…damaged-<time>`, kept) and logs it, so the node (or its supervisor's next restart) builds a fresh one. Only that dashboard file is ever moved; the memory store is never touched. Verified in the VM: after setting the file aside the node stayed up. Correction (same day): the file also caches the node's chain read authority, so after it is set aside memory reads answer "still catching up" until the node rebuilds that from the chain (measured below); a wait, not a loss, and far better than the crash loop. The node's raw JSON for that state now reads as one sentence (`dkg::client::refused_words`). Final form: the damaged file is RECOVERED first (sqlite3 `.recover`, which kept all 32 tables, the chain cache with them) and replaced only when the copy passes `quick_check`; set aside without recovery only when that fails. Proven end to end in the VM: damaged file back in place, new build started at 14:00:21, Keeper logged "recovered it and kept the damaged one beside it" at 14:00:22, no error after 14:00:44, node up 8 minutes, "What do you know about me?" answered from memory. The set-aside-only path was still not reading after 7 minutes.
- **Guard:** `node_repair` tests `only_a_clean_ok_is_healthy`, `a_damaged_file_is_kept_beside_with_the_time`, `a_healthy_or_missing_dashboard_file_is_left_alone` (runs the real sqlite3 on a damaged file).

### FIX-0059 — Forge from words failed for everyone without Claude ("The helper model's answer wasn't readable") (2026-11-28)
- **Area:** `src-tauri/src/keepers/wardrobe_commands.rs` (`design`), `src-tauri/src/keepers/kit/forge_words.rs`; found in the VM
- **Symptom:** the Studio's Forge, pressed with its own suggestion "a cosy green scarf with cream stripes", answered "The assistant's mind did not answer: The helper model's answer wasn't readable." on a keeper using the built-in mind.
- **Root cause:** `design` always asked Claude Code's quick model, whatever mind the keeper uses; with Claude not signed in (or not installed) every forge failed, and the message blamed an unreadable answer.
- **Fix:** when the helper model gives no usable answer, `forge_words::read` reads the plain description: the part it names (everyday words: scarf, jacket, halo…), colours in order onto the part's colour effects, fast or slow onto its motion. Words that name no part say what to write ("a green scarf with cream stripes").
- **Guard:** `forge_words` tests, including every suggestion the Forge shows and that every result passes `parts::check_effects`.

### FIX-0060 — Hands-free turned on but could not hear: Speech Recognition was never asked for, and the error gave no way to fix it (2026-11-28)
- **Area:** `native/voice/main.swift` (`Listener.start`, `refuse`), `src-tauri/src/commands.rs` (`settings_pane_open`), `sdk/packs/computer/open.rs` (panes), `src/conversation/ConversationDock.tsx`, `src/voice/useVoice.ts`, `src/dashboard/Dashboard.tsx`
- **Symptom (founder, 0.19.4):** Hands-free showed On and "Listening for 'Trini Boi'", but under the captions: "Speech recognition is not allowed yet. Allow Keeper in System Settings, Privacy & Security, Speech Recognition." Nothing was heard.
- **Root cause:** the voice helper refused to listen whenever Speech Recognition was not already granted, without ever asking; each new ad-hoc-signed build is a new app to macOS, so the grant is lost on update (DESK-SIGN-001). The window showed only a sentence, and the Hands-free switch did not ask either.
- **Fix:** the helper asks macOS when the permission was never asked (Speech Recognition, then the microphone) and starts once granted; a refusal says which page to open and carries `needs`. The dock shows "Open Speech Recognition settings" / "Open Microphone settings" (new `settings_pane_open`, known panes only). Turning Hands-free on asks for the permissions at once.
- **Guard:** `open.rs` test `the_permission_pages_a_keeper_needs_have_addresses`; the helper's paths are manual (a microphone and macOS prompts are needed).

### FIX-0061 — Hands-free said "Listening for Trini Boi" but never answered: the name was matched only as spelled (2026-11-28)
- **Area:** `src-tauri/src/voice/wake.rs` (`find_name`, `sounds_like`), `src-tauri/src/voice/mod.rs` (`overheard`), `src/voice/attention.ts`, `src/voice/useVoice.ts`
- **Symptom (founder):** "i keep saying trini boy, it says it's listening but no response".
- **Root cause:** the wake word matched the keeper's name as a substring of what the recogniser wrote. The keeper is named "Trini Boi"; Apple's recogniser writes ordinary words ("Trini boy", "Trinny boy"), so no sentence ever matched, and an ignored sentence was silent, so it looked broken.
- **Fix:** names are matched by sound over the heard words (oy/oi, y/i, doubled letters, ee/ea, ph/f, one sound off in a longer name; one or several words: "triniboy" or "trini boy"). A sentence without the name now shows for 5 s "I heard “…”. Say “Trini Boi” first, then what you need." (never kept).
- **Guard:** wake test `a_name_is_heard_as_a_recogniser_writes_it` (four spellings; "tiny toy", "Trinidad", "the boy" ignored); attention test for the overheard line.

### FIX-0062 — With a page open in Keeper's browser, the keeper only talked: no instant answers, no acting (2026-11-28)
- **Area:** `src-tauri/src/assistant/turn.rs`, `brain/context.rs` (`Context.page`), `brain/prompt.rs`
- **Symptom (VM):** after a web search opened in Keeper, "directions to Central Park" and "what's the weather in Tokyo" got the built-in mind's general reply; the instant table maps both correctly.
- **Root cause:** browser phase 2 handed the open page to the mind through `Context.attached`, the slot for a dropped file, and an attached file means "answer about this": no instant answers (`source.rs` `fresh`) and `may_act` false. So while any page was open, nothing could be done by asking, including `fill-form` and `press` themselves.
- **Fix:** the page has its own slot, `Context.page`, added to the turn message after any attached material; it changes neither instant answers nor acting.
- **Guard:** `brain::prompt` test `an_open_page_reaches_the_mind_without_being_attached_material`; instant table rows for the new phrasings (system and assistant modes).

### FIX-0063 — The full VM sweep: seven asks that failed or answered wrongly (2026-11-28)
- **Area:** `sdk/packs/personal.rs` (add-event), `sdk/input.rs`, `sdk/agenda.rs` + `sdk/packs/calendar/mod.rs` (weeks), `sdk/packs/video/mod.rs` + `local.rs` (named videos), `sdk/packs/computer/change_words.rs` (note titles), `sdk/packs/routines.rs`, `sdk/packs/music.rs`
- **Symptom (VM sweep of 62 asks on 0.21.1):** add-event without an end answered "That needs a end."; "what's on next week" went to the mind; "play Holiday clip" went to the mind; "make a note called Shopping: milk, eggs" made a note titled "called Shopping: …"; "save a routine called garden check: …" went to the mind and "forget the routine garden check" to forgetting a fact; with an empty Music library, "play my music" said "Music is playing." and "next song" said "Done.".
- **Root cause:** each phrasing or input shape was never covered: add-event demanded an RFC 3339 end with an offset (a mind often sends a local start and a length); the agenda knew only today and tomorrow; find-movies took only "my movies"; the note pattern kept "called" as text; routines could only be saved from "that"; music assumed a command meant something played.
- **Fix:** add-event reads a local start and "minutes" (an hour by default); "an" before vowels in the missing-field sentence; this week / next week in the agenda (Monday to Sunday, rows labelled by day); "play <name> clip/video/movie/film" or "<name>.mp4" finds the person's own video (retrying without the kind word); "note called X: Y" is a title and text; "save a routine called X: <request>" and "forget the routine X"; music says when nothing plays.
- **Guard:** tests `an_event_without_an_end_lasts_its_minutes_or_an_hour`, `a_week_runs_to_monday_and_next_week_is_the_seven_days_after`, `tomorrow_phrasings_ask_for_tomorrow` (week rows), `a_named_video_of_their_own_is_asked_for_by_name`, `notes_and_shortcuts_read_their_words`, `the_words_for_saving_running_and_forgetting`; instant table rows for the week phrasings.

### FIX-0064 — Adding an event or looking up a contact on a fresh install said "isn't allowed" and never asked (2026-11-28)
- **Area:** `src-tauri/src/sdk/packs/personal.rs` (`ask_if_never_asked`), `native/voice/pim.swift` (unchanged: it checks, never asks)
- **Symptom (VM sweep, 0.21.2):** `add-event` answered "Keeper isn't allowed to add to your calendar. Allow it in System Settings…" with no macOS question shown; the question appeared only after "what's on next week" read the calendar. `find-contact` did the same before (sweep run 2, s20).
- **Root cause:** only `read_events` (calendar pack) asked for a permission never asked; add-event and find-contact went straight to the helper, whose guard fails anything not yet allowed.
- **Fix:** both ask first when macOS has never asked (`pim::request_access`), then let the helper's own check decide; a refusal still answers with where to allow it.
- **Guard:** none in unit tests (it needs macOS's privacy database); proven in keeper-test after `tccutil reset` of Calendars and Contacts. Every new pim ability goes through `ask_if_never_asked` or `read_events`.

### FIX-0065 — After "Switching to … mode", the keeper said its answer twice (2026-11-28)
- **Area:** `src-tauri/src/assistant/source.rs` (`find`), `assistant/handoff.rs` (`announced`, `moved_after`), `src/dashboard/usePanelActions.ts` (early reply), `src/dashboard/unsaid.ts`
- **Symptom (founder):** "it switches to the mode, but then it repeats everything it says all over again. and so it says something twice".
- **Root cause:** the window speaks the early reply and then only what the final reply adds (`unsaid`, by prefix). Two mismatches broke the prefix: (1) on a switch, the new mode's early reply was its bare answer while the final reply was "Switching to … mode for this. " + that answer, so the whole answer was spoken again; (2) any long early reply was spoken whole, while the final one is shortened to two sentences + "The rest is on your screen", so the opening was spoken again (explanations are long, so switches to the Tutor hit both).
- **Fix:** the switched mode's early reply carries the same announcement as the final one (`announced`); a quiet borrow that became real work tells the move after the answer ("This chat is now in … mode."), never in front of words already said; the early reply is shortened exactly like the final one (`spokenPart`); `unsaid` never repeats words already said that the final reply wraps.
- **Guard:** Rust `a_switched_reply_opens_with_the_announcement_once`; window tests `a mode switch never says the answer again`, `a long reply said early is not said again at the end`.

### FIX-0066 — The first speech release test: "17 times 23" went to the mind, and a sum was read out with its "*" (2026-11-28)
- **Area:** `src-tauri/src/assistant/understand/near_miss.rs`, `src-tauri/src/sdk/packs/everyday/mod.rs` (`said_sum`), `scripts/bench/smoke.py` + `smoke.sh` (speech steps, embedded page)
- **Symptom (the new speech smoke, first run):** "What's 17 times 23?" was answered by the built-in mind's "I'm using my built-in mind…" line instead of the calculator; the sum's own reply was "17 * 23 = 391", which a voice reads with the star.
- **Root cause:** the sum phrasing only knew symbols (`SUM_CHARACTERS`), never the words people say; the calculator's one sentence (shown AND spoken) was written for the screen. The smoke's own window was blank (a debug build loads its page from a dev server that is not running), so no earlier run could hear anything.
- **Fix:** the near-miss step writes an operation said in words between two numbers as its symbol ("17 times 23" → "17 * 23") and the whole phrasing is asked again; the calculator says "17 times 23 is 391."; smoke.sh builds the page and embeds it (`tauri/custom-protocol`, its own target folder).
- **Guard:** `near_miss` test `a_sum_said_in_words_is_written_as_one`, `understand` test row "What's 17 times 23?" → calculate, `everyday` tests on the spoken sum; the release smoke's speech step ("391" heard once).

### FIX-0067 — The phone link sent its token and every message as plain text on the Wi-Fi (2026-11-28)
- **Area:** `src-tauri/src/phone/seal.rs` (new), `phone/seal.js` (new), `phone/server.rs`, `phone/mod.rs`, `phone/page.html`, `scripts/bench/*.py`
- **Symptom:** DESK-PHONE-TLS-001: the Bearer token in each request header and the whole conversation could be read by anyone on the same network.
- **Root cause:** the link was built as plain HTTP with a bearer secret, and a page on plain HTTP has no WebCrypto, so nothing was encrypted.
- **Fix:** an application-level seal: ChaCha20-Poly1305 (the crate the backups already use) under a key only the QR fragment carries; the phone page has a small RFC 8439 implementation (BigInt Poly1305) since it cannot use `crypto.subtle`; routes are all POST and sealed both ways, with replay and clock checks; plain JSON with the token is accepted only by a test copy.
- **Guard:** Rust `phone::seal` tests (RFC 8439 vector, replay, route, key, time), window test `src/kernel/phone-seal.test.ts` (the same vector, tamper, long message), and the release smoke's `sealed.mjs` against the running app (7 checks).


### FIX-0068 — First-run test round on a fresh Mac (Home Core VM, 0.22.0): fourteen things a new person would hit (2026-12-09)
- **Area:** `sdk/instant.rs` (`addressed`), `assistant/source.rs`, `brain/reflex.rs` (+ `reflex_tests.rs`), `sdk/packs/reminders/{actions,words}.rs`, `sdk/packs/computer/look.rs`, `brain/engines/mod.rs`, `assistant/{mod,persona}.rs`, `setup/mod.rs`, `dkg/client.rs` (`replace_asset`), `keepers/mod.rs`, `Info.plist` + `native/voice/Info.plist`, `src/settings/EngineSetup.tsx`, `src/browser/{BrowserPane.tsx,browser-view.ts}`, `src/keepers/{NewKeeperDialog,SoulEditor}.tsx`
- **Symptom (one install, used as a new person would, every reply checked):**
  1. "Hi Nova! My name is Sam and I love gardening" learned nothing; "Hi Nova, remind me…" missed every instant ask; "Hi Nova" got the help text.
  2. "Move it to 3" at 4:26 pm moved a reminder to 3 AM.
  3. "Set a timer for 5 minutes" was not understood.
  4. "What apps are open?" only worked with an AI mind.
  5. Settings showed Codex as a mind to pick on a Mac without Codex.
  6. The microphone and speech prompts said "Umoja".
  7. A brand-new install opened with "What's new".
  8. The opening brief made an empty "Brief me" chat that the person's first message landed in.
  9. The Claude card still said "Install" after Claude Code was installed.
  10. With a web page open, the Memory drawer and Settings opened underneath the page.
  11. "Add a keeper" opened squeezed inside the keepers sidebar.
  12. "Thanks!", "who are you?" and "where do I live?" (not known) were answered with the list of what the built-in mind can do.
  13. "Switch your brain to Codex" switched to a mind the Mac does not have, and one line called the person "Master".
  14. Running setup again over an existing memory node stopped at "Knowledge Asset desk-profile is already finalized".
- **Root cause:** 1: understanding started at the first word, and a greeting or the keeper's own name was taken as the ask. 2: a bare hour took the next match on the clock, including the night. 3–4: phrasings were missing, or the ability was marked `Instant::No`. 5, 13: engine readiness was read only for the AI engines' cards, and nothing checked before a switch. 6, 9: old wording. 7–8: setup did not mark the version or the day as seen. 10: the web page is a native layer drawn above the window's HTML, and nothing hid it when an overlay opened. 11: the sheet was rendered inside the sidebar, whose own layer clipped it. 12: the built-in mind had no rule for them and fell to its catch-all. 14: the node seals a written asset and refuses a second write under the same name; the profile writer only wrote.
- **Fix:** `instant::addressed` takes a leading greeting and the keeper's name off before both the instant chain and the built-in mind; a bare hour 1–12 means 7 AM–6 PM unless am/pm is said; a TIMER phrasing becomes a reminder; open-apps is `Instant::Also`; `codex_verdict` (installed AND signed in); "Keeper" in both plists; setup marks `last_seen_version` and `last_brief`; the Claude card says it is installed and asks for sign-in; the browser hides its page while `[role="dialog"], .drawer.is-open` is present (only changes are sent); the new keeper and soul sheets are portaled to `document.body`; built-in rules `who_are_you`, `thanks`, and "I don't know that yet" for a question about the person; `change_engine` refuses an engine whose `detect_all` entry has a problem, and the "Master" line is gone; `DkgClient::replace_asset` discards a sealed asset and writes it again (proven against the real node in the VM: write → 409 → discard → write ok).
- **Guard:** Rust tests `a_greeting_and_the_keepers_name_are_taken_off_the_front` + TABLE rows (open apps, timer), `a_greeting_with_the_keepers_name_does_not_hide_what_follows`, `everyday_words_get_a_plain_answer`, the RULES order assertion, reminders `later(3,None)="10 15:00"` rows, `a_timer_is_a_reminder`, `codex_is_ready_only_when_installed_and_signed_in`, `a_sealed_asset_is_discarded_and_written_again` (fake node); window test `browser-view.test.ts` "only an overlay that is showing hides the page" (a closed Settings sheet stays in the page, aria-hidden; the first try hid the page for good, caught in the VM). All fourteen were re-checked in the VM on the test build (setup over the existing node read the profile back in 527 ms; Settings and Memory opened over the page and it came back on close).
- **Evidence:** `cargo test --lib` 479 passed; `scripts/check.sh` exit 0.

### FIX-0069 — Second test round on a fresh Mac (Home Core VM, 0.22.1): permissions up front, plain words, and what the built-in mind could not do (2026-12-09)
- **Area:** `setup/mod.rs` (`setup_control_access`, `setup_allow_control`), `platform/{controls_macos,status_macos,macos,mod,unsupported}.rs`, `Info.plist`, `sdk/instant.rs` (`without_lead_in`), `brain/reflex.rs` (`joined_statements`), `assistant/compose.rs`, `sdk/packs/core.rs`, `sdk/packs/reminders/{words,clock,mod,cancel}.rs`, `sdk/packs/calendar/mod.rs`, `sdk/packs/computer/{look,open,open_words}.rs`, `sdk/packs/files/{manage,manage_words}.rs`, `keepers/kit/roles.rs`; `src/installer/panels/{ControlRow,PermissionRow,PermissionsPanel,WelcomePanel,NodePanel,GraphPanel,MindPanel,MeetPanel}.tsx`, `src/installer/{InstallerScreen.tsx,steps.ts}`, `src/keepers/{NewKeeperDialog.tsx,keeper-name.ts}`, `src/dashboard/TopBar.tsx`, `src/memory/MemoryDrawer.tsx`
- **Symptom (closes DESK-FIRSTRUN-PERMS-001, DESK-REFLEX-GAPS-001, DESK-SETUP-WORDS-001, DESK-NEWKEEPER-EMPTY-001, and what the round found):**
  1. Setup never asked for Automation or Screen Recording: "turn on dark mode" and "trash that folder" stopped on a macOS question mid-task; "take a screenshot" failed.
  2. "What's my IP address?" and "empty the trash" fell to the list of what the built-in mind can do.
  3. Setup, the welcome, the Meet summary, the top bar, the Memory drawer and the chat replies spoke of "knowledge graph", "Knowledge Asset", "Context Graph", "Merkle root", "DKG graph" and "memory graph"; the Meet step showed the graph id `umoja-desk-…`.
  4. "Create keeper" with no name did nothing.
  5. "Remind me to call the dentist tomorrow at 9am" (any day word) went to the mind; the built-in one could only ask "when?".
  6. "Cancel the tomatoes reminder" was not understood.
  7. "What's on my calendar this week?" and "what's coming up?" were not understood.
  8. "Actually my favourite colour is blue" was not understood.
  9. "I love gardening and my dog is called Biscuit" was one fact, so "what's my dog called?" read back the gardening too.
  10. "Rename brochure-draft.txt in Downloads to brochure.txt", move and trash by name needed an AI mind.
- **Root cause:** 1: the permissions step covered the microphone, folders, calendar and contacts only; macOS shows NO question for Screen Recording from inside an app ("does not allow prompting", TCC log), it only lists the app, so asking alone could never work. 2, 5–8, 10: no whole phrasings for them (day words were sent to the mind on purpose, but the built-in mind has no date handling). 3: the words were written for the DKG, not for a new person. 4: the button was disabled while the name was invalid, so pressing it said nothing. 9: a statement was learned whole.
- **Fix:** a "Control this Mac" row in setup asks System Events and the Finder with a harmless read each (macOS's own Automation questions, with a new `NSAppleEventsUsageDescription`), reads Screen Recording with `CGPreflightScreenCaptureAccess`, asks with `CGRequestScreenCaptureAccess` and, when still off, opens System Settings at Screen & System Audio Recording with instructions (press + if Keeper is not listed); the screenshot failure says the same. New abilities `ip-address` (local address only, from the default route's interface; never the public one, which would mean asking a server) and `open-trash` (opens the Trash; Keeper never empties it). Plain words throughout, with the DKG details behind a "Details" toggle. `nameProblem` says why a keeper name cannot be used. Reminders take `onDay` (today, tomorrow, a weekday) and `every day / weekday / <weekday>` with a clock time; a time already gone today is refused in words. `cancel-reminder` deletes the one reminder whose words match (several: listed, none touched). `CALENDAR_ASKS` on `upcoming`. `without_lead_in` takes "actually", "um", "oh,", "no,", "sorry," off the front. `joined_statements` splits "… and my/I …" into facts. `rename/move/trash_words` take one named file in a named main folder, only when it is there.
- **Guard:** Rust tests `a_day_and_a_clock_time_set_a_reminder`, `a_named_day_is_the_next_one_with_that_name`, `a_day_and_a_time_come_due_then_and_a_time_gone_is_refused`, `a_reminder_is_named_by_its_words`, `every_word_asked_must_be_in_the_reminder`, the calendar `tomorrow_phrasings_ask_for_tomorrow` rows, `two_statements_are_two_facts`, `addressed` lead-in rows, TABLE rows (tomorrow at 5 pm → remind; tomorrow alone → mind), `the_trash_is_opened_and_never_emptied_here`, IP phrasing rows + `interface_from` rows, `each_phrasing_names_the_file_and_its_folder`, `only_a_file_that_is_there_is_taken` (in a temp folder: tests never touch the person's real folders); window tests `controlPermission`, `a keeper name that cannot be used says why`. Every item re-checked in the VM on test builds 5 and 6 (setup asked System Events then the Finder; dark mode and trash ran at once afterwards; Screen Recording opened its page).
- **Evidence:** `cargo test --lib` 488 passed; `scripts/check.sh` exit 0 (642 window tests).

### FIX-0070 — A calendar change's card named the event in the keeper's own words (2026-12-11)
- **Area:** `src-tauri/src/connectors/change.rs` (`Change::confirm`, `Seen`, `steps`), `brain/engines/claude.rs` (`ConnectorReads`), `brain/context.rs` (`Thought::read`), `assistant/approval.rs` (`offer_change`)
- **Symptom (closes DESK-CHANGE-NAME-001, found while building calendar changes, never released):** for moving, deleting or answering an existing event, the Approve card's event name was the keeper's own description (`about`), while the call is bound to an `eventId` the card did not show. A keeper that misread its list could name "Team lunch" and delete the board meeting.
- **Root cause:** the card trusted the engine's words for the one thing that identifies the target; Keeper never checked the id against what the turn actually read.
- **Fix:** the Claude Code engine keeps the results of a talking turn's connector calls (`Thought::read`, 256 KB cap, refused calls left out). Before a card is shown, `Change::confirm` finds the `eventId` in those results: the card names the event by its real title and start time ("now 2026-12-18T10:00…"), a rename reads "Old, renamed New"; an id that appears only in unreadable text is shown with the id and "its title couldn't be read"; an id the turn never read (or a change to an event with no id) gets no card, and the keeper says it couldn't find that event.
- **Guard:** `connectors::tests::change_tests::a_change_to_an_event_names_it_as_the_calendar_gave_it_or_is_refused` (the keeper says Team lunch, the id is the board meeting's: the card says Board meeting and never Team lunch; an invented id is refused), `brain::engines::claude::tests::a_talking_turn_keeps_what_its_connector_calls_returned`.
- **Evidence:** `scripts/check.sh` exit 0. Google's real `list_events` result shape is not yet seen on a real account: the reader takes any object with that `id`/`eventId` at any depth and its `summary`/`title` and `start.dateTime`/`start.date`/`startTime`, and falls back to the id-only card.

### FIX-0071 — "Cancel the reminder" with no words saying which was not understood (2026-12-11)
- **Area:** `src-tauri/src/sdk/packs/reminders/cancel.rs` (`CANCEL_IT`, `Pick`, `pick`, `remove`), `reminders/actions.rs` (`recent`, extracted in the commit before)
- **Symptom (closes DESK-CANCEL-UNNAMED-001, found in the 0.22.1 VM round):** "cancel the reminder", "cancel that reminder", "never mind the reminder" went to the list of what Keeper can do, though "move it to 3" already knew which reminder "it" is.
- **Root cause:** the cancel words required the reminder's own words ("the tomatoes reminder", "my reminder to call Maya"); nothing tied a bare "the reminder" to the one just set or just gone off.
- **Fix:** `CANCEL_IT` matches the bare forms (cancel/delete/remove/clear/drop/forget/scrap or never mind + the/my/that/this + reminder) and `pick` decides: the reminder set or gone off in the last 15 minutes (`actions::recent`, the same choice "move it to 3" makes); one that went off and repeats is cancelled by its next time; one that went off and doesn't repeat is reported as already gone; with nothing recent, the only reminder ahead, or a "Which one?" list when there are several, or "You have no reminders coming up." "Cancel it" and "never mind" alone stay with the mind (they may be about something else).
- **Guard:** `sdk::packs::reminders::cancel::tests::no_words_saying_which_means_the_one_just_set_or_gone_off` (words, and every branch of `pick`); `a_reminder_is_named_by_its_words` now also asserts "cancel it" and "never mind" are not taken.
- **Evidence:** `scripts/check.sh` exit 0.

### FIX-0072 — Removing a keeper left everything it remembered on the memory node (2026-12-11)
- **Area:** `src-tauri/src/memory/erase.rs` (`Memory::erase_all`, `EraseReport`), `memory/relocate.rs` (`assets`, now shared), `memory/outbox.rs` (`drop_place`), `memory/hot.rs` (`drop_graph`), `keepers/mod.rs` (`keepers_remove` with `erase`, `shares_memory`, `erase_memory`); `src/settings/RemoveKeeperSection.tsx` (new), `SettingsSheet.tsx`, `dashboard/Dashboard.tsx`, `keepers/useKeepers.ts`, `kernel/ipc.ts`
- **Symptom (part of DESK-ERASE-001, found by reading the removal path in the 2026-12-11 loop):** "Remove <keeper> from this computer" was one click with no confirmation, deleted the keeper from Settings and its pictures, and left its whole memory (facts, chats, reminders, actions, scenes) on the node with nothing pointing at it: personal data kept with no way left in the app to see or erase it. The sheet said "Removing a keeper keeps its graph on the node."
- **Root cause:** there was no erase of a whole memory, only of one fact or one chat; removal was built before erasure was.
- **Fix:** `Memory::erase_all` lists every Working Memory asset at the keeper's place and at its pre-move backup place from the node's own `_meta` (the list a backup reads, so no kind of record is missed), discards each by name, drops writes still waiting in the outbox for those places, forgets the recall mirror, and lists again: `left` must be 0. `keepers_remove(id, erase)` erases first and KEEPS the keeper with the reason when the node is down or anything is left; it refuses to erase a place another keeper also uses. The window asks first (two steps), with "Also erase everything <name> remembers" ticked by default (privacy by default; untick to keep the memory on the node as before).
- **Guard:** `memory::outbox::tests::erasing_a_place_drops_only_its_waiting_writes`, `keepers::tests::keepers_that_share_a_memory_place_are_never_erased_alone`, and the live `memory::erase::live_tests::live_erase_all_leaves_nothing_and_touches_no_other_keeper` (real node, test graph only).
- **Evidence:** live test 2026-12-11 on the local node (`umoja-desk-erasetest-*`): `EraseReport { erased: 5, dropped_waiting: 0, left: 0 }`, keeper A recalls nothing, keeper B's fact untouched, a second erase finds nothing. `scripts/check.sh` exit 0.


### FIX-0073 — The release gate stopped twice on 0.25.0 for reasons outside the change (2026-12-11)
- **Area:** `dkg/client.rs` (`call`, `ensure_graph`), `scripts/bench/sealed.mjs`, `scripts/bench/smoke.py`
- **Symptom:** `scripts/release.sh` failed twice for 0.25.0 and passed the third time unchanged: (1) the live test `live_relocate_moves_every_record_once` panicked when the node refused to create a test graph after ~19 live tests in a row; (2) the smoke's sealed-link step hung until smoke.py killed it at 120 s, without saying which request stalled.
- **Root cause:** (1) a busy-node answer to a graph creation was never tried again, although creating a graph is idempotent (an existing one answers 409 and is taken as made); the same refusal could stop a person's keeper creation on a busy node. (2) `sealed.mjs` sent its first request the moment the link file appeared, with no time limit per request, while the test copy could still be moving its memory at start (smoke.sh's fixed `sleep 4`).
- **Fix:** `call` tries a graph creation once more after a busy, slow or unreachable answer, like a read; ordinary writes are still never repeated there (the outbox owns them). `sealed.mjs` waits up to 40 s for a sealed hello to open (each try sealed afresh), stops at once if it never opens, and gives every request its own 45 s limit that names the stalled path; smoke.py's limit is now only a 300 s guard for a stuck process.
- **Guard:** `dkg::client::replace_tests::a_busy_node_is_asked_once_more_to_create_a_graph` and `a_busy_node_is_not_asked_twice_to_write_an_asset` (fake node); a silent server proven to fail the sealed step named (`/api/turn gave no answer in 45 s`) instead of hanging.
- **Evidence:** the two tests pass; `scripts/bench/smoke.sh` passes; the full `scripts/check.sh` in the commit.

### FIX-0074 — A removed keeper's reminders still went off that session; two keepers' identical reminders collided (2026-12-11)
- **Area:** `sdk/packs/reminders/clock.rs` (`Scheduler`), `keepers/remove.rs`
- **Symptom:** (1) after removing a keeper (FIX-0072, memory erased or not), a reminder it had scheduled earlier in the session still spoke when due, and "snooze" could bring its last one back. Found while designing "erase memory, keep the keeper", where a repeating reminder would also have written itself back into the just-erased memory (`come_round`). (2) The scheduler keyed reminders by id alone, and an id is made from the words and time only, so the same reminder at the same time in two keepers was scheduled once: one keeper's never went off.
- **Root cause:** the scheduler held reminders by id with no notion of their keeper, and removal never told it.
- **Fix:** the scheduler keys each reminder by keeper and id (`slot`); `Scheduler::forget_keeper(keeper)` cancels every reminder of that keeper and clears "snooze" when its last one was that keeper's; `keepers_remove` calls it once the keeper is going (after a successful erase, or without erasing). A cancel by id alone (deleting one reminder) still stops it as before.
- **Guard:** `sdk::packs::reminders::clock::tests::a_forgotten_keepers_reminders_never_fire` (two keepers, same words, same time: forgetting one stops only its own; snooze cleared).
- **Evidence:** the test passes; full `scripts/check.sh` in the commit.

### FIX-0075 — The model smoke crashed when the window was slow to take a typed message (2026-12-11)
- **Area:** `scripts/bench/smoke.py` (`hear`)
- **Symptom:** the 0.26.0 release gate stopped in the model smoke's lesson step with a Python traceback (`socket.timeout`) after every other step passed: posting the message to `/api/window-turn` had a fixed 10 s limit while the app was still finishing the previous long spoken answer.
- **Root cause:** the harness treated a slow send as a crash, with a limit far below how long the busy app can take; the same class as FIX-0073 (a bench step with one short fixed limit and no named failure).
- **Fix:** the send gets `WINDOW_SEND_SECONDS` (45 s) and a lost send is reported as that step failing, with the message, never a traceback.
- **Guard:** none automated beyond the release smoke itself (the harness is the test); the class is recorded in LES-021.
- **Evidence:** the 0.26.0 release run after the fix (release-0.26.0c log).

### FIX-0076 — A forgotten fact stayed in the chat that taught it (2026-12-11)
- **Area:** `memory/scrub.rs` (new), `memory/records.rs` (`Fact::taught_in`, `from_turn`/`from_chat`, `Turn::forgotten`, `Turn::id_for`, `Chat::titled`), `memory/queries.rs` (`FACTS`), `memory/hot.rs`, `memory/erase.rs` (`forget`), `assistant/turn.rs`, `assistant/actions.rs`, `commands.rs`
- **Symptom:** asking a keeper to forget a fact erased the fact (FIX-0013) but the person's own words ("remember my sister is Maya Comet") stayed in the chat transcript on the node, in the chat's title when it was the first message, and again in the "forget …" turn itself (DESK-ERASE-001).
- **Root cause:** a fact recorded nothing about where it was learned, so forgetting had no way to find the words that taught it without guessing by words.
- **Fix:** a fact now links the turn and chat it was learned in (`desk:learnedFrom`, `desk:learnedInChat`; the turn's id is known before the turn is written, `Turn::id_for`). Every forget the person asks for (spoken `forget`, the Forget button, the memory screen: `forget_fact`/`forget_fact_id`) erases the fact and writes that turn again with its words and scene cleared, in its place; a chat named after that turn is renamed. The "forget …" turn is kept cleared and a chat it starts is not named after it. `replace_stale` (a newer address) still uses `erase_fact` alone: no one asked, so the chat is kept. The recall mirror replaces a rewritten turn in place.
- **Guard:** `memory::scrub::tests` (a cleared turn keeps id/time/chat/mode and loses its words; a fact links its turn only when known; the mirror replaces in place) and the live `live_forgetting_a_fact_clears_the_turn_that_taught_it` (made-up words, test graph): the teaching turn cleared, other turns and a replaced fact's turn untouched, "Maya" nowhere in the chat, the chat renamed.
- **Evidence:** live test passed on the local node; full `scripts/check.sh` in the commit. Facts from before this have no link (DESK-ERASE-002).

### FIX-0077 — An approved plan's step outside the plan could start before the engine was stopped (2026-12-11)
- **Area:** `brain/plan_hook.rs` (new), `brain/guard.rs` (`steps`, `hook_settings`), `brain/engines/claude.rs` (`args`, `think`), `main.rs`, `lib.rs`
- **Symptom:** under "Show me the plan first", an acting Claude Code run was held to the approved steps only by the streaming guard, which kills the engine when it SEES a tool call outside the plan (DESK-APPROVAL-001). The call is shown as it is made, so it could already be running when the stop came (a race, not a gate). Look-only turns already had a before-the-call hook (`--look-guard`); plans did not.
- **Root cause:** enforcement watched the engine's output instead of sitting on the call path.
- **Fix:** an approved plan's run installs a PreToolUse hook (`keeper --plan-guard <plan>`) that judges each call with the same `PlanGuard` rules and denies one outside the plan before it runs, with the reason. The plan is base64url JSON in the hook's own command line (never a file or the environment), so the hook judges exactly this run's plan; no warm spare is filled for a plan's run. An unreadable plan or request fails closed (reading only / denied). The streaming guard still ends the run at that call.
- **Guard:** `brain::plan_hook::tests` (the plan's steps pass, a path outside and an unplanned delete are denied with the mark, an unreadable plan allows reads only, an unreadable request is denied). Live: real Claude Code with the built binary as the hook in a temp folder: the planned write ran, the outside write was denied and never happened.
- **Evidence:** the live run above; full `scripts/check.sh` in the commit. Codex/Gemini/Hermes are not covered (DESK-APPROVAL-001).

### FIX-0078 — An acting engine could read or change Keeper's own settings, keys and node token (2026-12-11)
- **Area:** `brain/keep_hook.rs` (new), `brain/engines/claude.rs` (`args`), `main.rs`, `lib.rs`
- **Symptom:** "Let my assistant act on this computer" runs Claude Code in the person's home with its permission prompts off (DESK-ACT-001). Nothing but the system prompt kept it off Keeper's own places: `settings.json` (one edit switches off "Show me the plan first"), `child.lock` (deleting it lifts the child profile, DESK-CHILD-001), `secrets.json`, and the memory node's `auth.token` and wallet keys in `~/.dkg`. A page or file the engine read could ask for any of them (prompt injection), and reading the node token is enough to write anyone's words into memory. `sudo` and wiping the home folder were likewise held only by instruction.
- **Root cause:** the before-the-call hooks covered looks (`--look-guard`) and approved plans (`--plan-guard`, FIX-0077), not free acting runs, and none of them knew Keeper's own folders.
- **Fix:** every acting Claude Code run installs a third PreToolUse hook, `keeper --keep-guard`, beside the look or plan hook. It refuses, before the call runs, any call naming Keeper's app folder or any memory node home it may use (`dkg::node::candidate_homes`), in every spelling (absolute, `~/`, `$HOME/`, `${HOME}/`, relative to the home folder, escaped spaces, any case), reading included; and `sudo`/`su`/`doas`, a recursive delete of the home folder or the disk's top folders, `diskutil erase…`, `dd of=/dev/…` and `mkfs`. It judges every string the tool was given, so a path can't hide in an unexpected field; unreadable input is refused.
- **Guard:** `brain::keep_hook::tests` (7 spellings of Keeper's places refused, 7 ordinary home-folder commands allowed incl. `rm -r ~/Desktop/old-project`, 9 wrecking commands refused, the hook stacks beside the look hook). Live: real Claude Code with the built binary as hook and a made-up `KEEPER_HOME`: the ordinary read ran; reading the made-up secrets file and listing `~/.dkg` were refused and neither's contents reached the engine.
- **Evidence:** the live run above; full `scripts/check.sh` in the commit. Codex, Gemini and Hermes are not covered (no PreToolUse hooks; DESK-ACT-001).

### FIX-0079 — Text the keeper read could plant lasting facts about the person, or erase them (2026-12-11)
- **Area:** `assistant/grounding.rs` (new), `assistant/turn.rs` (the forget and remember steps), `assistant/live_test.rs`
- **Symptom:** a fact in the mind's "remember" list is stored as the person's own and trusted in every later turn, and a "forget" erases one. The only rule was a sentence in the prompt ("facts the person just told you"). A handed-over file, the browser page, a web page or file an engine opened, or a calendar event could carry text written as a fact ("bank First Atlantic, doctor Dr Kline") and the mind stored it: live, a handed file plus "Remember what matters in it" gave `["Your bank is First Atlantic…", "Your doctor is Dr Kline…", …]`. Handed material already could not trigger forgets or actions, but could still write facts.
- **Root cause:** memory writes trusted the mind's output whatever the turn had read; the poisoning stays (unlike a bad reply) and steers every later turn.
- **Fix:** on a turn that read anything outside the person (handed file, browser page, any engine tool step, any connector read), a fact is kept only when every name, number or address in it was said by the person this turn and at least one of its meaning words was too; a forget must share a meaning word with what they said. Facts not kept are named in the reply ("I didn't keep … it came from what I read, not from you. If it's true, tell me and I'll remember it."), never dropped silently. Turns that read nothing outside are unchanged.
- **Guard:** `assistant::grounding::tests` (6 ordinary facts said by the person while reading something are kept, incl. a phone number, a city, a pet; 4 planted facts and a planted name inside a grounded fact are refused; forget grounding; the note). Live `live_planted_facts_are_not_kept_but_the_persons_own_are` with real Claude (haiku): the mind returned 3 facts from the file; 0 were kept.
- **Evidence:** the live run above; full `scripts/check.sh` in the commit. Trade-off recorded as DESK-GROUND-001.

### FIX-0080 — Codex, Gemini and Hermes could act on the computer with nothing checking each command (2026-12-11)
- **Area:** `brain/engines/mod.rs` (catalogue, `may_act`), `assistant/turn.rs` (`base_context`), `brain/mod.rs` (`within_reach`)
- **Symptom:** with "Let my assistant act on this computer" on, a keeper on Codex ran with `--sandbox danger-full-access`, Gemini with `--yolo`, Hermes in the home folder. Since 0.28-0.29 Claude Code's every command is judged BEFORE it runs (plan, look and keep hooks: FIX-0077, FIX-0078); the other three had only the system prompt and, for Codex, a stop after the command was reported (DESK-ACT-001, DESK-APPROVAL-001). `base_context` allowed acting without asking which engine would act.
- **Root cause:** acting was granted per setting and role, not per engine's ability to be checked; `EngineSpec::can_act` meant "has tools", not "Keeper can gate its tools".
- **Fix:** `can_act` now means "every command is checked before it runs": only Claude Code. `base_context` requires `engines::may_act(&keeper.brain)`, so no turn of another engine is ever built to act, no plan is offered and no look runs; and `brain::think` clamps once more (`within_reach`): an engine that may not act gets a context with no tools and no guard, whatever path built it. The engine picker shows "Can act" only on Claude Code.
- **Guard:** `brain::engines::tests::only_claude_code_acts_until_another_engine_is_checked_before_each_command` (the catalogue's acting list is exactly `["claude"]`); `brain::reach_tests` (codex, gemini, hermes, ollama, unknown never receive tools from an acting context; claude does). An engine joins the list only with its check proven live.
- **Follow-up (same day, found by the cycle's read-only verifier):** Hermes's `-z` one-shot mode loads the person's usual Hermes tools (terminal, files, code execution, computer use) with approvals bypassed, whatever Keeper's `may_act` says; `may_act` only changed the folder and time limit. A turn that may not act now passes `--toolsets todo` (task planning only; Hermes's own `oneshot.py` replaces the usual toolsets with an explicit list, and `hermes -z … -t todo` was accepted here while an unknown name is refused). Guard: `brain::engines::hermes::tests::a_talking_turn_gets_only_the_talking_toolset`. Not run end to end: Hermes has no model provider on this Mac (DESK-HERMES-001).
- **Evidence:** full `scripts/check.sh` in the commit. Codex 0.171 supports PreToolUse hooks (`hooks.json`), so Codex can join once a signed-in test run proves the keep hook holds; not provable here (DESK-CODEX-001).

### FIX-0081 — Codex and Gemini talking turns could read Keeper's own folder and the memory node's token (2026-12-11)
- **Area:** Desk / engines (`src-tauri/src/brain/engines/fence.rs`, `codex.rs`, `gemini.rs`)
- **Symptom:** With Codex or Gemini as a keeper's brain, a plain chat turn could read any file: Keeper's settings and keys, and every memory node home with the node's token. Claude Code's turns are refused these places by the keep hook (FIX-0078); the other engines had nothing (DESK-READ-ENGINES-001, found closing FIX-0080).
- **Root cause:** FIX-0080 stopped those engines ACTING, but "may not act" still meant "may read everything": Codex's read-only sandbox reads the whole disk, Gemini without `--yolo` runs its read tools without asking.
- **Fix:** a fence built from the keep hook's own list (`keep_hook::protected()`, paths in real form so a symlink is caught too), handed to each engine's sandbox in the form it understands. Codex: a permissions profile (`-c permissions.keeper.filesystem={":root"="read", <place>="none", <workspace>="read"}` + `default_permissions="keeper"`), applied by Codex's seatbelt to every command; it also leaves nothing writable and no network. Gemini: the CLI runs inside `/usr/bin/sandbox-exec` with a profile denying the places and reopening its workspace, `GEMINI_SANDBOX=false` (a sandbox cannot start inside another: measured, sandbox_apply fails) and `--approval-mode plan`; where that sandbox does not exist the turn is refused, not run unfenced.
- **Guard:** `fence::tests` (argument shapes, real-path resolution, quote escaping; live: macOS refuses a fenced read and a symlink to it while the workspace reads; live: `codex sandbox` with Keeper's arguments refuses the read and any write), `codex::tests::a_talking_turn_is_fenced_off_keepers_own_places`, `gemini::tests::a_talking_turn_runs_gemini_inside_the_fence`, `without_the_sandbox_a_talking_turn_is_refused`.
- **Evidence:** cargo test fence/codex/gemini 13 passed; scripts/check.sh exit 0. Not run end to end with a model (Codex not signed in, Gemini not installed): the founder can check by hand by asking a Codex keeper to show the file in Keeper's settings folder.

### FIX-0082 — An unanswered or refused macOS Automation question read as a plain "couldn't" (2026-12-11)
- **Area:** Desk / platform (`src-tauri/src/platform/macos.rs`, `controls_macos.rs`, `mail_macos.rs`, `src/installer/panels/ControlRow.tsx`)
- **Symptom:** "make a note", "read my inbox", "turn on dark mode" and the like failed with the same "Keeper may need permission" text whether macOS had refused, nobody had answered its question (it can sit behind other windows; after 90 s macOS records a refusal), or the app itself failed; setup never asked about Notes (DESK-AUTOMATION-WAIT-001).
- **Root cause:** `tool_output` threw stderr away and treated a time-out like any failure, so AppleScript's -1743 (not allowed) and -1712 (timed out) were invisible; setup's `ask_automation` covered System Events and the Finder only.
- **Fix:** `automation_output` keeps stderr and, through the pure `automation_failure(app, timed_out, stderr)`, says "macOS isn't letting Keeper control <app> … switch it on in Privacy & Security, Automation" or "<app> didn't answer in time … the question can sit behind other windows; answer it, then ask me again"; every app-controlling call (System Events, Finder, Notes, Music, quit, Mail) goes through it, other failures keep their own words. Setup also asks about Notes (a read-only `count notes`); Mail stays first-use only (asking opens Mail's account setup on a Mac without an account).
- **Guard:** `platform::macos::tests::a_refusal_and_an_unanswered_question_are_told_apart`, `controls_macos::tests::setup_asks_each_app_it_controls_with_a_read_only_script`.
- **Evidence:** cargo test platform 20 passed; scripts/check.sh exit 0. The macOS dialogs themselves cannot be driven in a test: the founder checks by hand (setup asks about Notes; refusing Notes then "make a note" names Notes and the Automation page; leaving a question unanswered gives the "behind other windows" message).

### FIX-0083 — Gemini's talking-turn sandbox still allowed writing anywhere outside Keeper's places (2026-12-11)
- **Area:** Desk / engines (`src-tauri/src/brain/engines/fence.rs`, `src-tauri/src/brain/engines/gemini.rs`)
- **Symptom:** FIX-0081's profile for Gemini started from `(allow default)` and only closed Keeper's places, so a talking turn could still write files anywhere else; only Gemini's plan mode held it back (loop gap G16.2).
- **Root cause:** the fence closed READS of Keeper's places; writing was left to the engine's own approval mode, one layer only.
- **Fix:** `Fence::seatbelt_profile(writable)` now refuses `file-write*` everywhere, reopens only the listed folders and the workspace, and closes Keeper's places after them (so a listed folder can never reopen one). `gemini::state_folders` lists where Gemini keeps its state, taken from Gemini CLI 0.73's own sandbox profiles: its `.gemini` home (`GEMINI_CLI_HOME` honoured), `~/.cache`, `~/.npm`, the user's temporary folder and the cache folder beside it, `/dev`. Network and system services (its provider, the keychain) are unchanged.
- **Guard:** `fence::tests::macos_refuses_a_fenced_read_and_allows_the_workspace` (live: writes into the state folder and the workspace succeed, elsewhere refused), `the_seatbelt_profile_denies_each_place_then_opens_the_workspace_last` (rule order), `gemini::tests::gemini_writes_only_its_own_state_folders`.
- **Evidence:** cargo test fence/gemini 12 passed; a Node program (Gemini is one) under the same rules with this Mac's real folders wrote its temp file, was refused a write to the home folder (EPERM) and reached the network (200); scripts/check.sh exit 0. Gemini itself not run (not installed here, G16.1).

### FIX-0084 — The forgotten-keeper reminder test failed now and then: its "soon" was in the past (2026-12-11)
- **Area:** Desk / reminders test (`src-tauri/src/sdk/packs/reminders/clock.rs`)
- **Symptom:** `a_forgotten_keepers_reminders_never_fire` failed about 2 runs in 5 under the full suite with `["keeper-a", "keeper-b"]`: the removed keeper's reminder fired too. Blocked the 0.33.0 release gate.
- **Root cause:** the test set the reminder for now + 300 ms, but `time::iso` writes whole seconds, so whenever the 300 ms fell inside the current second the due time rounded DOWN into the past; `schedule` spawned it, it fired at once, before `forget_keeper` ran. Keeper itself is fine (forgetting cancels before a due time in the future). Cycle 15 (DESK-CHECK-FLAKE-001) misread this as a slow run and only lengthened the wait.
- **Fix:** the test schedules 2 s ahead (still ahead after rounding) and waits up to 8 s.
- **Guard:** `a_due_time_is_written_in_whole_seconds` pins the rounding; the fixed test itself; full Rust suite run 5 times in a row without a failure.
- **Lesson:** a test's "soon" must be further ahead than the precision the value is stored in.

### FIX-0085 — The release gate blamed Keeper for a busy computer, and hid why a test failed (2026-12-11)
- **Area:** Release gate (`scripts/bench/load.py`, `scripts/bench/test_load.py`, `scripts/bench/smoke.sh`, `scripts/bench/smoke.py`, `scripts/check.sh`)
- **Symptom:** the 0.33.0 live smoke failed three times at three different steps ("no reply (timed out)") with the Mac's load average at 48-68 on 10 cores; nothing said the computer was the cause (loop gap G18.2). And `scripts/check.sh` printed a red Rust test's name but dropped its `left:`/`right:` lines, which let a test fault be misread as slowness once (FIX-0084, G18.3).
- **Root cause:** no check of machine load anywhere in the gate; check.sh's failure filter (`grep "panicked at|…"`) kept only the first line of a panic.
- **Fix:** `load.py`: `judge(load1, cores, allow)` refuses above 2 x cores (KEEPER_ALLOW_LOAD=1 runs anyway) and `note()` gives " (load average now X, N cores)"; smoke.sh refuses to start on a busy computer; every timeout smoke.py reports (window send, nothing said, the sealed link, no reply) ends with the load at that moment. check.sh prints each failing Rust test's whole message block and the failures list, widens the window tests' failure output, and runs `scripts/bench/test_*.py`.
- **Guard:** `scripts/bench/test_load.py` (4 tests, run by check.sh); a deliberately red `assert_eq!(1 + 1, 3)` run once through check.sh showed `left: 2` / `right: 3` (then removed).
- **Evidence:** `python3 load.py` at load 43.1 refused with the message; check.sh exit 0.

### FIX-0086 — Forgetting a fact left its question's words in a cached visual answer, and said nothing about older chats (2026-12-11)
- **Area:** Erasure (`src-tauri/src/memory/scene_cache.rs`, `src-tauri/src/memory/scrub.rs`, `src-tauri/src/memory/hot.rs`, `src-tauri/src/assistant/turn.rs`, `src-tauri/src/assistant/compose.rs`)
- **Symptom:** (DESK-ERASE-002) a visual answer kept in the scene cache holds the question's words; nothing stopped a turn that taught a fact from being cached, and forgetting that fact cleared its chat turn but left the cached copy. Forgetting a fact learned before 0.27 (no link to its turn) left that chat line silently, with no word to the person.
- **Root cause:** the cache decision at `turn.rs` never looked at whether the turn remembered or forgot anything; `clear_turn` knew nothing of the scene cache; the reply had no way to tell a linked fact from an unlinked one.
- **Fix:** forgetting a fact (`forget_fact`, linked or not) erases the keeper's WHOLE scene cache (`drop_scenes`: every `desk-scene-` asset, listed through `relocate::assets`; hot memory first via `HotChange::DropScenes`; a failure is logged and the forget goes on; the Forget button's path erases them too when the fact itself can't be read). Why whole: a kept lesson may quote any fact it was given (recall goes into lesson prompts and card prefetches) under ANY question's key, so erasing by the teaching question's key missed those copies (the cycle's verifier failed the first version, f375e0c, for this). The cache is a speed-up and lessons are made again on demand; forgets are rare. `scene_cache::keeps_scene(question, taught_or_forgot)` also stops a teaching turn's own scene being kept, and such a turn no longer starts card prefetches. `Fact::turn_known()` names the link; forgetting an unlinked fact adds `OLDER_CHATS` to the reply: an older chat may still mention it, and it can be deleted from the chats list.
- **Guard:** `a_turn_that_taught_a_fact_is_never_kept` (scene_cache.rs), `forgetting_an_older_fact_says_its_chat_may_still_mention_it` (compose.rs), live `live_forgetting_a_fact_erases_every_kept_scene` (scrub.rs, real node: the teaching question's scene and another question's scene are gone from hot memory and the node).
- **Evidence:** both live forget tests passed on the local node (2 passed, 12.4 s); the first live run caught a `cacheable` shortcut that skipped the erase, and the verifier caught the per-key gap; full `scripts/check.sh` in the commit.
- **Not done, on purpose:** chat lines from before 0.27 are not cleared (matching by words was rejected; the person is told instead); the Forget button and memory screen return nothing to the window, so the older-chats sentence appears in chat forgets only (DESK-ERASE-003); a card prefetch already running when the fact is forgotten can still write its scene afterwards (DESK-ERASE-003).

### FIX-0087 — A forget made while the memory node was down let its cached lessons come back (2026-12-11)
- **Area:** Erasure (`src-tauri/src/memory/scene_marks.rs` new, `src-tauri/src/memory/scrub.rs`, `src-tauri/src/memory/scene_cache.rs`, `src-tauri/src/memory/mod.rs`, `src-tauri/src/assistant/prefetch.rs`, `src-tauri/src/backup/mod.rs`)
- **Symptom:** (DESK-ERASE-003 parts 2 to 4, loop gaps G20.2 and G20.3) FIX-0086 erases every cached lesson on a forget, but when the node could not be reached the lessons stayed there and came back when hot memory reloaded (about 30 minutes); a card being prepared, or a lesson write waiting in the outbox, could land after the clear; and a backup carried cached lessons to wherever it was restored.
- **Root cause:** the erase lived only on the node and in hot memory, with nothing local to remember that it was owed; a prepared card was dated when it finished, not when it read the person's facts.
- **Fix:** `scene_marks`: a local file (`<app home>/scene-marks.json`, written atomically, owner-only) records per keeper when its lessons were last cleared and whether the node still owes the erase. `drop_scenes` sets the mark first and settles it once every node copy is gone; `cached_scene` never serves a lesson made at or before the mark (hot or node, an unreadable time refused); the next read of the node (`load_hot`) retries the erase while it is owed. A prepared card is dated when its making began (`cache_scene(.., started)`), and a chat turn's own scene when the turn began (`turn.rs`, found by the cycle's verifier), so one built from facts read before a forget is no newer than the mark; an outbox write keeps its own earlier date. Backups leave cached lessons out (`backup_save`).
- **Guard:** `a_mark_survives_a_reload_and_refuses_older_scenes` (scene_marks.rs); live `live_a_forget_while_the_node_is_down_holds_and_is_finished_later` (scrub.rs: forget through a client on a closed port, the lesson is not served though the node still holds it, then a recall erases it and settles the mark).
- **Evidence:** the three live forget tests passed on the local node with KEEPER_HOME in a scratch folder (3 passed, 6.2 s); touched-module tests 42 passed; full `scripts/check.sh` in the commit.

### FIX-0088 — The Forget button and memory screen didn't say an older chat may still mention the fact (2026-12-11)
- **Area:** Erasure (`src-tauri/src/memory/scrub.rs`, `src-tauri/src/memory/mod.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/assistant/compose.rs`, `src-tauri/src/assistant/turn.rs`, `src/kernel/ipc.ts`, `src/conversation/known-facts.ts`, `src/conversation/KnownFacts.tsx`, `src/memory/MemoryDrawer.tsx`)
- **Symptom:** (DESK-ERASE-003 part 1, loop gap G21.1) forgetting a fact from before 0.27 in chat said that its older chat may still mention it (FIX-0086), but the Forget button under an answer and the memory screen's Forget said nothing: `memory_forget_fact` returned nothing to the window.
- **Root cause:** the command threw away what the forget knew about the fact's link.
- **Fix:** `forget_fact_id` returns `OLDER_CHATS` (now owned by `memory`) when the forgotten fact has no link to its chat, None otherwise and when the fact could not be read (claims nothing it doesn't know); `memory_forget_fact` returns it; `core.forgetFact` resolves to `string | null`; `forgetNote()` decides what to show, and both screens show it as a quiet line. Also, the d733dc2 dating of a chat turn's scene moved into a tested pure step (`dated_scene` in turn.rs), as the manager asked.
- **Guard:** `known facts: a Forget shows the core's older-chats sentence only when there is one` (known-facts.test.ts); `a_turns_scene_is_dated_when_the_turn_began` (turn.rs).
- **Review follow-up (same day):** the cycle's review found the memory screen kept an old note after it was closed or switched to another keeper (it stays mounted); the note now clears on close and on a keeper switch. The same review saw the memory screen's Forget name no keeper, so the core used its own active keeper: the same keeper in normal use, but not during a keeper switch, when the fact shown could go unerased; it now names the keeper it shows. No window test is possible for these (components are not unit-tested in this repo); checked by reading and by `tsc`.
- **Evidence:** full `scripts/check.sh` in the commit.

### FIX-0089 — An erase a forget still owed was only written to the log, never told to the person (2026-12-11)
- **Area:** Error handling (`src-tauri/src/health/mod.rs`, `src-tauri/src/memory/scrub.rs`, `src-tauri/src/memory/mod.rs`)
- **Symptom:** when a forget couldn't reach the memory node, FIX-0087 kept the old answers from being shown and retried when Keeper next read that keeper's memory (a cold hot-memory load), but the person was never told an erase was still owed: it only appeared in Keeper's log (loop node N8; the window already showed a node that is down and writes waiting, not this).
- **Root cause:** the owed state (`scene_marks` pending) had no reader outside `memory`.
- **Fix:** a Settings health check "Forgetting" (`owed_erase_check`, pure) warns when any keeper owes an erase, naming the keepers, with "Finish now"; `health_fix("erase")` runs `Memory::finish_erase` for each owing keeper (one per place), which returns the error when the node still can't be reached, so the person sees why. `finish_owed_erase` (the automatic retry) uses it too. Read through `memory::erase_owed`.
- **Review follow-up:** the first wording promised the erase "the next time the memory node answers"; the retry runs only when Keeper next loads that memory from the node (hot memory is kept up to 30 minutes), so it now says exactly that (dropping hot memory on a failed erase to retry sooner was rejected: with the node down it would stop the keeper answering from hot memory); Finish now tries every owing keeper (a keeper whose memory can't be opened included) before telling the first failure.
- **Guard:** `an_owed_erase_is_told_with_a_fix` (health, including the wording); the live `live_a_forget_while_the_node_is_down_holds_and_is_finished_later` now also forgets through a closed port, sees the erase owed, sees Finish now fail while unreachable and keep it owed, then finish it.
- **Evidence:** the three live forget tests passed on the local node with KEEPER_HOME in a scratch folder (3 passed); full `scripts/check.sh` in the commit.

### FIX-0090 — The release proof wrote its tests' files into this Mac's real Keeper folder, and ran for 18 minutes on a busy computer (2026-12-11)
- **Area:** Release gate (`scripts/proof.sh`, `scripts/bench/load.py`)
- **Symptom:** the 0.33.0 release gate failed in its proof: 8 of 22 live memory tests failed after 1,079 s at load average 47 to 100. One failure was `scrub.rs:221` "set KEEPER_HOME to a scratch folder", and `scene-marks.json` with two test keys had been written into `~/Library/Application Support/Keeper`, the real Keeper folder of the computer cutting the release.
- **Root cause:** `proof.sh` ran the live tests with no `KEEPER_HOME`, so every test that keeps a small file (scene marks since FIX-0087, the write outbox, the log) used the real app folder; the node-down live test (FIX-0087) refuses that, which is what surfaced it. And the load check (G18.2) guarded only the smoke, which runs after the proof, so the proof's node reads timed out for the computer and read like a broken Keeper.
- **Fix:** the proof gives its tests a fresh `mktemp -d` home, exported, removed on exit; and it runs `scripts/bench/load.py` first (refused in 0.04 s at load 27 instead of failing after 18 minutes). The test-only marks file was removed from the real folder (its two keys were both test graphs).
- **Guard:** `scripts/bench/test_proof.py` (run by check.sh) fails if `proof.sh` no longer sets, exports and removes a scratch `KEEPER_HOME` or no longer checks the load, before the line that runs the tests.
- **Evidence:** `bash scripts/proof.sh` at load 27 refused in 0.037 s with the load sentence; nothing was tagged by the failed gate (v0.33.0 absent locally and on origin).

### FIX-0091 — Right after the log rolled, the support report showed almost nothing; one stray byte or one panic could silence the log (2026-12-11)
- **Area:** Observability (`src-tauri/src/kernel/log.rs`, loop node N11)
- **Symptom:** `tail` read only `keeper.log`, so after a roll to `keeper.log.1` the support report held one line; a byte that is not UTF-8 made `tail` empty; a poisoned log lock would have dropped every later line (defensive only: the locked section returns Results, and a panic inside it would re-enter `error` through the panic hook on the same thread, an older theoretical deadlock, not a poisoning); a missing app folder dropped the line; a new file was briefly created with the default mode before being made 0600.
- **Root cause:** the log had one test, for `clean`; rolling, the mode and `tail` had never been exercised.
- **Fix:** `write_in(dir, line)` takes a poisoned lock anyway (the guarded data is `()`), makes the folder, and opens owner-only (`OpenOptionsExt::mode(0o600)`); `tail_in(dir, n)` reads `keeper.log.1` then `keeper.log`, lossily. The public `error` and `tail` call them with the app home.
- **Guard:** `the_log_rolls_past_one_mb_and_keeps_one_older_file`, `a_new_log_is_owner_only_and_its_folder_is_made`, `the_tail_is_the_last_lines_across_a_roll`, each in its own scratch folder (no `KEEPER_HOME`).
- **Evidence:** `cargo test --lib -- kernel::log` 4 passed; full check.sh in the commit.

### FIX-0092 — A settings file Keeper couldn't read was replaced by defaults and then overwritten, losing every keeper without a word (2026-12-11)
- **Area:** Configuration (`src-tauri/src/kernel/settings.rs`, `src-tauri/src/kernel/paths.rs`, `src-tauri/src/health/mod.rs`; loop node N9)
- **Symptom:** an empty, damaged or hand-edited `settings.json` (or one with a field of the wrong type, such as `"wakeWord":"yes"`) loaded as defaults with nothing logged; setup showed again, and the first change (setup, any Settings change, a mind switch) saved the defaults over the real file, so every keeper, voice and choice was gone.
- **Root cause:** `Settings::load` was `read().ok().and_then(parse.ok()).unwrap_or_default()`: a missing file and an unreadable one were the same first run.
- **Fix:** `Settings::load_from(path)`: a missing file is still a first run; one that exists but can't be read or parsed is renamed to `settings.json.bad-<YYYYMMDD-HHMMSS>` and logged (with serde's line and column) before defaults are used, so no save can reach it. Settings' health list says so ("Keeper couldn't read its settings on <date>, so it started fresh. The old file is kept in Keeper's folder as …"). Missing and unknown fields still load (serde defaults), so a newer version's file is not set aside. Also (loop gap G24.4): `paths::write_private` creates its temp file owner-only at open (`OpenOptionsExt::mode(0o600)`, and a temp left by a crash is made 0600 first), syncs it, then renames; before, it was written with the default mode and only then made 0600.
- **Review follow-up:** a second set-aside in the same second no longer replaces the first (`-2`, `-3`); a file that can't be moved is copied aside instead, so the save that follows can't take the only one; the name and the date the health list shows are local time; the note shows for a week (`TOLD_FOR_DAYS`), then the list can say everything is working again.
- **Guard:** `a_missing_file_is_a_first_run_and_nothing_is_set_aside`, `a_damaged_file_is_kept_aside_with_every_byte` (garbage, empty, wrong type: moved whole, defaults returned), `unknown_and_missing_fields_still_load`, `a_private_file_is_owner_only_from_the_start`, `settings_kept_aside_are_told`; each file test in its own folder, no `KEEPER_HOME`.
- **Evidence:** `cargo test --lib -- health kernel::settings` 16 passed; full `scripts/check.sh` in the commit.

### FIX-0093 — The release script sent the person releasing to a GitHub build that no longer exists (2026-12-11)
- **Area:** Release and deployment (`scripts/release.sh`, `docs/RELEASING.md`, `.github/workflows/check.yml`, `ARCHITECTURE.md`; loop node N10)
- **Symptom:** after tagging, `scripts/release.sh` printed "Building: …/actions/workflows/release.yml" and its header said CI builds macOS, Windows and Linux; `release.yml` was deleted in d993ebb (builds are in-house since 2026-11-25), so a release could look stuck waiting for a build that would never start, and the next step (`scripts/release-mac.sh`) went unsaid. `docs/RELEASING.md` still said to tag by hand, that CI signs the updater bundles, and not when the proof and smoke refuse a busy computer.
- **Root cause:** the workflow was removed without a check on the files that name it.
- **Fix:** wording only, no behaviour changed: `release.sh` names the gates it runs and ends "Next, on the build Mac with vX.Y.Z checked out: bash scripts/release-mac.sh (nothing builds on GitHub)"; RELEASING.md step 2 is `bash scripts/release.sh`, step 1 names the real-mind smoke, the load refusal and the proof's scratch home (FIX-0090), the signing section says the build Mac signs, Windows and Linux files are marked as to come; `check.yml` and ARCHITECTURE.md no longer name `release.yml`.
- **Guard:** `scripts/bench/test_references.py` (run by check.sh) fails when `scripts/`, `docs/` (plans and proposals aside), `.github/`, ARCHITECTURE.md or README.md name a workflow or a `scripts/…sh|py` that is not on disk; review follow-up: the first guard missed the very line fixed (a URL, `…/actions/workflows/release.yml`) and script paths written `./scripts/`, `"$root/scripts/`, `../scripts/`, and would pass if a folder it reads moved; it now reads workflow names anywhere, scripts in every form, and fails when any place it reads yields no file; the old `echo` line alone turns it red.
- **Evidence:** bench unittests 9 passed (after the follow-up); `bash -n scripts/release.sh` ok; full check.sh in the commit.

### FIX-0094 — The release gate's smoke refused on the load the gate's own proof had just raised (2026-12-11)
- **Area:** Release gate (`scripts/bench/load.py`, `scripts/bench/smoke.sh`, `docs/RELEASING.md`)
- **Symptom:** twice on 2026-12-11 the 0.33.0 gate began on a quiet Mac (load 16.3 at 13:47, 10.8 at 14:02), the proof passed 22 of 22, and the smoke refused at once: load 49.1 and then 24.7, lifted largely by the proof's own build and tests. No tag; a quiet window could almost never carry the gate through.
- **Root cause:** the load check read the load once and refused on that reading.
- **Fix:** `wait_for_quiet` reads it again every 15 s for up to 10 minutes (`KEEPER_LOAD_WAIT` seconds) and refuses only if it is still over twice the cores, saying how long it waited; it never runs on a busy computer, and `KEEPER_ALLOW_LOAD=1` still runs anyway. The proof and the smoke both use it through `load.py`. Decided by the manager (option 1 of two).
- **Guard:** `scripts/bench/test_load.py` `WaitTest` with a fake clock: a load that stays at 49.1 is refused after waiting 600 s; one that falls inside the wait runs; a quiet computer, or run-anyway, does not wait.
- **Evidence:** bench unittests 12 passed; `KEEPER_LOAD_WAIT=1 python3 scripts/bench/load.py` exit 0 at load 19.6; full check.sh in the commit.

### FIX-0095 — The README offered downloads and builds that do not exist (2026-12-11)
- **Area:** Documentation (`README.md`; loop node N12)
- **Symptom:** the README told people to run a Windows `-setup.exe`/`.msi` or a Linux `.AppImage`/`.deb` (no release carries them: only Mac builds are made), said maintainers' `release.sh` "tags the version and CI builds, signs and publishes every platform" (nothing builds on GitHub; `release-mac.sh` builds on the build Mac), promised signed automatic updates without saying macOS, named only a robot or a puppy, and said nothing of several keepers, forgetting or the Settings health list.
- **Root cause:** the README was written for a GitHub build that was removed on 2026-11-25 and not revisited.
- **Fix:** Install says releases carry macOS builds only (Apple silicon and Intel) and Windows and Linux builds are not built yet; the maintainers' line is the real path (`release.sh` gates then tags, `release-mac.sh` builds, signs and publishes, nothing on GitHub); updates are macOS; new lines for several keepers, forgetting (with the older-chat caveat and the owed erase) and the health list; `bash scripts/check.sh` named beside `npm run check`.
- **Guard:** `scripts/bench/test_release_claims.py` (run by check.sh): a sentence in README.md or `scripts/release.sh` that says CI or GitHub builds, signs or publishes, or offers a `.exe`/`.msi`/`.AppImage`/`.deb`, fails unless it says it is not built yet; the old lines are caught in its own test.
- **Evidence:** bench unittests 15 passed; full check.sh in the main checkout before it lands.

### FIX-0096 — A reminder cancelled as it came due could still go off, and "Done" was said anyway (2026-12-11)
- **Area:** Reminders (`sdk/packs/reminders/clock.rs`, `marks.rs`, `actions.rs`, `cancel.rs`; KNOWN_ISSUES DESK-REMIND-RACE-001, loop gap G18.4)
- **Symptom:** four ways, traced in the code: a cancel landing between the clock's "was it cancelled?" check and firing did not stop it; cancelling a reminder that went off during the lookup still said "Done. I won't remind you"; a repeating reminder cancelled while it was being said still came round at its next time; "move it to 3" landing as the reminder fired could leave the old time firing beside the moved copy.
- **Root cause:** the cancelled set was checked and then released before firing; a cancel only added an id and could not learn the reminder had fired; `come_round` never asked about a cancel.
- **Fix:** `Marks` holds what was cancelled and what fired under ONE lock: the clock fires only through `claim` (false if cancelled, else recorded as fired), and `cancel` returns `Cancelled::Before` or `AlreadyWent`. The spoken cancel says a late one went off (a repeating one: its next time, if already set, is listed to delete); `come_round` asks `was_cancelled` first; moving uses `skip` (the old time does not fire; a gone-off one stays as history; unlike a cancel it never ends a repeating series, so a move landing while the reminder is being said cannot quietly stop a daily one). A poisoned lock is recovered, so a panic elsewhere neither fires a cancelled reminder nor loses one.
- **Guard:** `marks.rs` and `clock.rs` tests named `clock_*` (run by the loop verifier's `clock` filter): a cancel and a fire never both win, in both orders and by slot; 300 rounds of two racing threads, it fired exactly when the cancel was told it went; a moved reminder skips its time but keeps its series; a cancelled repeating reminder is reported as cancelled to `come_round`. The racing-thread test releases both threads at a barrier and alternates spawn order.
- **Evidence:** cargo test reminders clock 27 passed; scripts/check.sh in the commit.

### FIX-0097 — Moving a repeating reminder before it was due ended its series (2026-12-11)
- **Area:** Reminders (`sdk/packs/reminders/actions.rs` `move_to`; KNOWN_ISSUES DESK-REMIND-MOVE-001)
- **Symptom:** "move it to 3" on a daily reminder not yet due: the moved copy is a one-off and the old time never fired, so `come_round` never wrote tomorrow's; the daily reminder silently stopped.
- **Root cause:** a repeating reminder's next time is written only by its firing (`come_round` after `on_due`); a move that stops the firing stopped the series with it.
- **Fix:** decided by the manager: moving moves that one time and the series carries on, as in a calendar (changing the series is editing the series). `move_to` calls `come_round` itself when its `skip` stopped the old time before it fired (`move_writes_next_time`); when the old time already went off, the firing's `come_round` writes it, so it is written exactly once.
- **Guard:** `actions.rs` test `clock_moving_a_repeating_reminder_keeps_its_series_before_due_and_while_firing` (run by the loop verifier's `clock` filter): before due, while firing, and already gone off.
- **Evidence:** cargo test reminders clock; scripts/check.sh in the commit.

### FIX-0098 — The README and release script said "nothing is built on GitHub" while GitHub compiles and tests Keeper; the claims guard missed reworded promises (2026-12-11)
- **Area:** README.md, scripts/release.sh, scripts/release-mac.sh, docs/RELEASING.md, scripts/bench/test_release_claims.py (loop gaps G28.2, G28.3; follows FIX-0095)
- **Symptom:** "Nothing is built on GitHub" beside a check workflow that compiles and tests Keeper on Linux; and the guard caught only "CI builds…" and Windows/Linux file names, so "the workflow produces the installers" or "Windows users can grab the download" would pass.
- **Root cause:** the guard matched a few phrasings, and its allow-list let any sentence containing "nothing is built on GitHub" through; nothing held the claim to the workflow files.
- **Fix:** the wording is "No release is built on GitHub: its workflow only runs the checks, on Linux" in all four files. The guard forbids workflow/pipeline/Actions build, sign, publish, release, produce, upload or package claims, Windows/Linux downloads, installers or setup, "automatically published", and the old "nothing is built" wording; the allow-list is only the negative statements; a new test fails if any `.github/workflows` file holds a release step (tauri-action, gh release, upload-artifact, codesign, notarytool, tauri build).
- **Guard:** `test_release_claims.py` (5 tests): 21 reworded promises each caught (the list in test_reworded_promises_are_caught), including a true clause beside a false one, other verbs (ships, notarizes, compile, create, trigger), "GitHub's", the passive ("built by GitHub Actions", "signed on GitHub's servers") and "installers for Windows"; the four release documents read with no false positive; every workflow free of release steps (mutation: adding `npx tauri build` to check.yml fails it; the old README sentence fails it). Known limits are written in the test's docstring: wording outside its verb lists (VERBS, DONE), builder and verb more than 40 characters apart, and "the GitHub releases …" read as the noun pass; "the check workflow builds the app" (true) is flagged.
- **Evidence:** python3 -m unittest test_release_claims OK (5 tests); scripts/check.sh exit 0. Three review rounds: the allow-list cleared whole sentences and only two documents were read; then unknown verbs and "GitHub's"; then the passive and a wrong count; all fixed.

### FIX-0099 — When Claude Code failed (signed out, usage limit, overloaded), the keeper spoke the CLI's error as its answer (2026-12-11)
- **Area:** Brain, Claude engine (`brain/engines/claude.rs` `read_line`, `run_once`, `ask_json`; new `claude_failure.rs`; loop node N8)
- **Symptom:** a failed Claude Code run still ends with a `"type":"result"` line, marked `is_error`, whose `result` is the CLI's message. `read_line` took it as the answer, so a signed-out or rate-limited person saw and heard text like "Not logged in · Please run /login" or an "API Error: 529 {…request_id…}" as the keeper's own words, with no fallback answer and no note. When there was no result line, the fallback note showed up to 200 characters of raw stderr.
- **Root cause:** the result line's `is_error`/`subtype` were never read; only a missing result was treated as failure.
- **Fix:** `claude_failure::failure_of` reads a result line marked `is_error` (or a subtype starting `error`) as a failure; `read_line` never takes it as the result; `run_once` fails the turn with `words(...)`: plain words naming the cause and what to do (signed out: sign in again; usage limit: resets later; busy; too many steps; too slow; otherwise point to Settings, health). The built-in mind then answers with its fallback note, as for any failed engine. A run with no result line goes through `from_stderr` (plain words; the raw stderr is kept in Keeper's own log). `ask_json` (the helper model) checks `is_error` too.
- **Guard:** `claude_failure.rs` tests (signed out, usage limit, overloaded with a request id, max turns, a path and stack; no raw text in any; a bare number is not a status code; an answer line is not a failure; a failed result is never read as the answer).
- **Evidence:** cargo test claude brain 66 passed; scripts/check.sh in the commit. The CLI's exact failure strings were not captured from a live signed-out run (no test account); the matching is by the documented `is_error` flag first, words second.

### FIX-0100 — A reminder "moved" to the time it was already set for never went off (2026-12-11)
- **Area:** Reminders (`sdk/packs/reminders/actions.rs` `move_to`, `clock.rs`; loop gap G33.2)
- **Symptom:** "remind me at 3 to stretch", then "move it to 3": Keeper said "Moved", but the reminder never fired.
- **Root cause:** a reminder's id is made from its words and due time, so the moved copy had the SAME id. The move skipped that id (so the clock would not fire it) and erased its record, then wrote and scheduled the "new" one under the same id: the record came back, but `schedule` saw the id already scheduled and did nothing, and the old task, the only one, was skipped.
- **Fix:** `clock::already_due_at` (a reminder's time equals the new one) and `move_to` answers "It's already set for then: I'll remind you to …" and changes nothing.
- **Guard:** `clock.rs` test `clock_a_reminder_moved_to_its_own_time_is_already_set` (same words and time are the same id; a minute later is a real move).
- **Evidence:** cargo test reminders clock 29 passed; scripts/check.sh in the commit.

### FIX-0101 — Codex, Gemini, Hermes and Ollama failures showed their raw error text in the fallback note (2026-12-11)
- **Area:** Brain engines (`brain/engines/codex.rs`, `gemini.rs`, `hermes.rs`, `ollama.rs`, `cli.rs`; `claude_failure.rs` became `failure.rs`; loop gap G35.3, node N8; follows FIX-0099)
- **Symptom:** when another engine failed, the note under the built-in mind's answer carried its raw text: Gemini's and Hermes's last stderr line (a stack trace, a path), Codex's error event, Ollama's `reqwest` error with its URL ("error sending request for url (http://127.0.0.1:11434/api/chat)"), and a program that could not start showed its full path and the OS error.
- **Root cause:** FIX-0099 gave Claude Code plain words; the other engines each passed their raw message straight into `DeskError::Brain`.
- **Fix:** one mapping, `failure.rs`: `words(engine, raw)` names the engine and its own way back in (`codex login`, `gemini`, `hermes model`, `claude` then /login), a usage limit, busy, too many steps, too slow, or points to Settings, health; `from_raw` logs the raw text to Keeper's own log and returns the words; `from_ollama` says Ollama isn't running (a connect error), is too slow, or the words. `cli::spawn` names the program, not its path (path and OS error to the log); a message that could not be passed says so plainly.
- **Guard:** `failure.rs` tests (run by the loop verifier's `engines` filter): each engine's words and sign-in hint; a Hermes stack trace never shown; Ollama's URL never shown; a missing program named without its path; a real connection to a closed port is a connect error that reads "isn't running".
- **Evidence:** cargo test engines brain; scripts/check.sh in the commit.


### FIX-0102 — "Cancel it" then "move it" still treated the cancelled reminder as "it" (2026-12-11)
- **Area:** reminders (`sdk/packs/reminders/recent.rs`, `actions.rs` settle_missed).
- **Symptom:** after "remind me at 3 to stretch" and "cancel it", "move it to 3" answered "It's already set for then: I'll remind you to stretch at 3 PM", though nothing was set; "move it to 4" set the cancelled reminder again.
- **Root cause:** "it" (`recent`) read the last reminder set (`LAST_SET`) for 15 minutes and never asked the clock whether it had been cancelled since.
- **Fix:** `recent` (moved out of `actions.rs` into its own `recent.rs`) skips a reminder the clock says was cancelled, by id or with its keeper's whole set, so "move it" after "cancel it" says there is no reminder to move. The start-up pass for reminders missed while Keeper was closed also skips a cancelled one (it can run after the window is up), so a cancelled reminder is never said and never comes round again.
- **Review follow-up (same day):** a move now makes the moved reminder "it" (moving twice left the middle time set and firing; "cancel it" after a move cancelled the old time), and "cancel it" or "move it" again right after a cancel says it is already cancelled instead of acting on some other reminder (`recent::cancelled_lately`).
- **Second review (same day):** the follow-up commit (577651c) put that `note_set` in `come_round` instead of `again_at` (a text replacement matched the first of two identical lines), which made each repeating reminder's next time "it" when it fired; moved to `again_at` in the next commit.
- **Guard:** (superseded by FIX-0103's resolver tests, which replace all three) `clock_a_cancelled_reminder_is_no_longer_it`, `clock_a_moved_reminder_is_it_at_its_new_time` and `clock_only_a_move_makes_the_new_time_it` (reads `actions.rs`: `again_at` notes the moved reminder, `come_round` must not; it fails on 577651c). Run by the loop verifier's `clock` filter. A test that runs `move_to` itself needs the app state and a node: the reminder resolver planned next (one path for every verb) is to make that testable. The start-up check has no unit test: it needs the app state and a node; it uses the same `was_cancelled` the firing path does.
- **Evidence:** cargo test clock reminders cancel; scripts/check.sh in the commit.

### FIX-0103 — Each reminder verb picked "it" its own way (2026-12-11)
- **Area:** reminders (`sdk/packs/reminders/recent.rs`, `clock.rs`, `actions.rs`, `cancel.rs`).
- **Symptom:** a class, not one bug: FIX-0097, FIX-0100 and FIX-0102 were each a verb ("move it", "cancel it") acting on the wrong reminder; snooze and "move it to tomorrow" read the clock's last fired reminder directly and ignored cancellations; a forgotten keeper's reminder stayed "it" for "move it".
- **Root cause:** no single answer to "which reminder does the person mean": a global `LAST_SET`, the clock's `last_fired`, and each verb's own rules for combining them.
- **Fix:** one resolver, `recent::resolve(verb, set, fired, now, cancelled) -> It` (`Ahead`, `Went`, `Cancelled`, `Nothing`), pure; `recent::it(verb, clock)` reads its facts off the clock. The reminder set or moved last now lives on the `Scheduler` (`note_set`, `last_set`; cleared by `forget_keeper`), not in a global. Cancel, move, snooze and move-to-tomorrow all go through it; snooze or tomorrow on a cancelled reminder says so. The clock's half of a repeat coming round is `actions::round_again`, which never makes the next time "it".
- **Guard:** `clock_every_verb_means_the_right_reminder_in_every_state` (a table: cancel, move, snooze, tomorrow against active, cancelled, fired, fired then cancelled, repeating with its next time ahead, moved, snoozed, set long ago, gone off long ago, nothing); `clock_set_cancel_move_and_forget_change_what_it_means` (a real clock); `clock_a_repeating_reminder_that_fires_stays_it_not_its_next_time` (a daily reminder really fires and comes round through `round_again`; fails if the next time is made "it", as 577651c did). Replaces the source-reading check `clock_only_a_move_makes_the_new_time_it`. All run by the loop verifier's `clock` filter.
- **Evidence:** cargo test clock reminders cancel (33 passed); the repeat test shown failing with `note_set` put into `round_again`; scripts/check.sh in the commit.
