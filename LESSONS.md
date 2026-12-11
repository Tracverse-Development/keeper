# Lessons

### LES-001 — Working Memory scopes every query to one Knowledge Asset (2026-11-25)
- **Context:** Forgetting a fact writes a `desk:Retraction` KA; the first `FACTS` query left retracted facts out with `FILTER NOT EXISTS { ?r desk:retracts ?f }`. On the real node (10.0.26) the retracted fact still came back. A direct join (`?r desk:retracts ?f . ?f schema:text ?t`) returned nothing, and `MINUS` kept everything.
- **Lesson:** In Working Memory each KA is its own scope: patterns that span two assets match nothing, so filters across assets silently pass everything. A mocked client could never show this (LES-011 in umoja-ark).
- **Rule added:** Every query reads one class; joins across records happen in Rust (`memory::Memory::facts` filters retractions). The query test fails on `NOT EXISTS` or `MINUS`. Prove every new query on the real node before it ships.

### LES-002 — An agent with tools and nowhere to show things builds web pages (2026-11-25)
- **Context:** Asked to "pull up some tables and show me how math works", Claude Code (allowed to act) wrote `~/Documents/Math/math-tables.html` and opened the browser. The keeper had no way to show anything inside itself, so the agent used the tools it had.
- **Lesson:** Give the engine a first-class display surface and tell it to use it: a typed, validated panel protocol (the Stage) plus an explicit rule never to create files or pages just to show something. Proven live: the same request now answers with six panels and no tool calls.
- **Rule added:** Every engine prompt carries `stage::RULES`; panels are a closed, capped set (`stage::read`); renderers draw text only.

### LES-003 — Identity is composed from parts that trade separately (2026-11-25)
- **Context:** The founder defined a keeper as soul (who), role (what it can do), body (species + wearables) and memory (what it experienced, on the DKG), each shareable on its own, never memories.
- **Lesson:** Keep these four as separate data with separate stores and validators; compose them only at turn time (soul brief + role brief + recalled facts + stage rules). Packs carry data only (no code), validated against the catalog, so a stranger's pack is safe to load.
- **Rule added:** `keepers::kit` owns souls, roles, species, parts, packs and inventory; packs are validated by `kit::packs::read`; roles gate skills and acting in `assistant`.

### LES-004 — A written Knowledge Asset is final; anything that changes is a new version (2026-11-25)
- **Context:** The 0.6 live tests found that a second write under an asset name answers 409 (`KA_ASSERTION_ALREADY_FINALIZED`), and that treating every error as "node down" filled the outbox with writes that could never succeed. The same 409 means "graph already exists".
- **Lesson:** On the DKG an asset is immutable once written: a record that changes (a soul, a cached scene, a setting) is a series of versions read newest-first, never an overwrite. And an error class decides what happens next: "unreachable" may retry, "already there" is done, "refused" is reported. Never collapse them into one.
- **Rule added:** `DeskError::Exists` for 409; `Memory::write` and the outbox never queue it; changing records use time-versioned asset names with newest-first reads (`inventory::version_name`, `scene_cache`).

### LES-005 — Measure speed through the real app, not a shell (2026-11-25)
- **Context:** A shell test said Claude Code took 4.7 s cold and 0.93 s warm, which suggested a 5x win from warm processes. Through Keeper's own code the gain was about 0.3 s: the shell runs included 3 s the CLI spends waiting for stdin when it is started with a prompt argument and an open stdin. The real costs were the model's first token (2.0 s main model, 1.0 s Haiku), recall (85 ms) and DKG writes before the reply (55 ms each).
- **Lesson:** Speed claims come from the app's own path with its own timings (`TurnResult.timings`), repeated over several rounds, never from a lookalike shell command.
- **Rule added:** `scripts/bench/run.sh` drives an isolated real Keeper through its test link and reports first words and done per turn; every speed change is judged by it.

### LES-006 — A wearable reads the body's shape, never the species (2026-11-25)
- **Context:** The founder wants anything one keeper can wear (a jacket) to work on another. Slots held three floating parts placed by anchor position only; anything worn ON a body would have needed per-species code (a robot jacket, a dog jacket).
- **Lesson:** Make the body publish what a garment needs (the surface rings at the slot, depth, squareness, reach, lean, limbs) and make every wearable an Adapter over that shape. Take the measurements from the SAME constants the rig is built from (one `<species>-shape.ts` per species), or the published shape drifts from the body it describes.
- **Rule added:** Worn slots carry `follow` + `shape` (`skins/catalog.ts`); parts get `PartFit` and never branch on the species id; `wearables-fit.test.ts` builds every worn part on every body offering its slot (and a made-up boxy one) and fails if anything sinks in or floats off.

### LES-007 — A worktree's dev server needs its own dependency cache (2026-11-25)
- **Context:** A preview served from this worktree answered `504 Outdated Optimize Dep` and logged reloads for files from another worktree: `node_modules` is a link into the main checkout, so `node_modules/.vite` is shared by every worktree's Vite at once.
- **Lesson:** Two Vite servers on one shared `node_modules/.vite` re-optimise each other's dependencies. Any throwaway preview server in a worktree sets its own `cacheDir`.
- **Rule added:** Previews under `misc/` start Vite with a config whose `cacheDir` is inside the preview folder.

### LES-008 — Benchmark the setup people actually have (2026-11-25)
- **Context:** rounds 1–10 measured 0.8 s first words on a Companion keeper with acting off, while every new person's first keeper is a System Administrator with acting on; the founder's own Keeper took 6–19 s.
- **Lesson:** a speed claim holds only for the profile it was measured on. Measure the default first-run profile and the founder's real settings, not the easiest one.
- **Rule added:** `scripts/bench/run.sh` has `PROFILE=admin`; a speed change is reported with both profiles.

### LES-009 — Working Memory assets can be discarded, so erasure is possible (2026-11-25)
- **Context:** DESK-ERASE-001 assumed DKG writes are additive only; the node (10.0.26) discards a Working Memory asset by name, sealed or not, and its triples leave the node.
- **Lesson:** read the node's lifecycle routes before designing around a limit; "a written asset is final" (LES-004) is about changing it, not removing it.
- **Rule added:** personal records are one asset each, named so they can be erased alone; every forget/erase goes through `Memory::erase_fact` (discard first, retraction only as the offline fallback).

### LES-010 — A painted surface and a per-frame animation must not both own one value (2026-11-25)
- **Context:** Round E2 made each paint zone repaintable live. The robot's torso already wrote `sheen` every frame (it breathes with presence), so a painted "metal" torso would have had its sheen rewritten 60 times a second, and toggling a lobe on and off each frame recompiles the shader each frame.
- **Lesson:** A look is a REST value; animation rides on it. Paint writes the rest values once per change (`look/zone-paint.ts` `PaintableMaterial.painted`) and any per-frame write scales from that painted rest, never from a constant. Physical-material lobes (sheen, clearcoat, iridescence) may switch on or off only when the look changes, so three.js compiles a variant once, never per frame.
- **Rule added:** Skins paint only in `Skin.paint` (called on a look change or a new skin); a per-frame material write in a skin reads `PaintableMaterial.painted`. Every species zone has its own material (the puppy's coat was one shared caramel), so a zone repaints exactly its own meshes.

### LES-011 — A check that greps test output can pass a red test (2026-11-26)
- **Context:** a commit went in with a red window test: the check was `node --test … | grep "ℹ (pass|fail)" && git commit`, and grep succeeds whatever the counts say.
- **Lesson:** a gate must fail on the runner's exit code, not on finding a summary line.
- **Rule added:** commits go through `scripts/check.sh` (tsc, window tests, core tests; `set -e`, exits on the first red).

### LES-012 — A check chained with ";" is no check (2026-11-26)
- **Context:** the one-graph memory commit (9ec18a7) ran `scripts/check.sh | tail; git add …; git commit`: the window structure guard failed (the kernel imported the DKG module; memory/mod.rs over 400 lines) and the commit went in anyway. The second time after LES-011.
- **Lesson:** a pipe to `tail` and a `;` both throw away the check's exit code.
- **Rule added:** commit only as `scripts/check.sh && git commit …` (never piped, never after `;`); read the check's last lines AFTER it has gated the commit.


### LES-013 — A live test runs where the real data lives (2026-11-26)
- **Context:** FIX-0026. Six reads addressed the node by a cache key that used to equal the graph id. Every live test ran on a whole scratch graph, where the key and the address are the same, so all were green while the released app could not read a keeper's level from its sub-graph.
- **Lesson:** a test proves only the shape it runs in. When the real data moves (a sub-graph, a new table, a new tenant), the tests move with it in the same change, and a value that is a label is given a name that cannot be mistaken for an address.
- **Rule added:** live memory tests use a sub-graph place; `structure.test.ts` fails if `hot_key()` reaches a node call.

### LES-014 — Motion layered on cloth moves its trim too, and never eats what lies over the trim (2026-11-27)
- **Context:** the 0.16 cloth sway. The cloak's billow had always pushed the shell out over its glowing edge piping, which stayed put. The first sway build moved the piping with the shell and clamped every vertex to its un-billowed rest radius: the swing ate the billow and bared a bright outline all round the cloak (seen only in a before/after frame sequence; stills looked fine).
- **Lesson:** a new motion layer on a garment moves every piece attached to that cloth by the same rule (trim, sparkles, edges), and the collision floor is the place before the new motion (billow included), not the build-time rest. Motion is judged on frame sequences beside the old build, never on one still.
- **Rule added:** `sway/drape-sway.ts` `displace` takes the pre-swing place as its floor; garments pass their trim through the same `garmentSway` with amount 0 (swing only).

### LES-015 — Under bloom, a surface is either a light or it is not (2026-11-27)
- **Context:** the God Keeper's glow work kept raising emissive and lights on the body; the bloom pass then took the ivory robe and polished gold as lights and every detail made for them vanished.
- **Lesson:** with a luminance-threshold bloom, radiance belongs to emitters (halos, rays, rims, motes); a lit surface that must show detail is held under the threshold by construction, not by tuning each light.
- **Rule added:** bodies meant to look radiant wear `parts/divine-light.ts` (soft ceiling + rim); a flare multiplies emitters freely but the body's lights through a cap.

### LES-016 — A system tool's fallback is a wrong answer; check the input it would silently ignore (2026-11-27)
- **Context:** the `time-in` ability (Keeper 0.17.0, lane os) asks `date` for the time with `TZ=<zone>`. For a zone it does not know, `date` prints UTC with no error, so "the time in Atlantis" (or a typo of a real zone) would come back confidently wrong. The same week, `system_profiler` returned the Wi-Fi name as the literal text `<redacted>`.
- **Lesson:** before trusting a system tool's answer, find what it does with input it cannot use (a default, a placeholder, a silent fallback) and check for that case in our code, so the keeper says "I don't know" rather than a plausible wrong answer.
- **Rule added:** `platform/status_macos.rs` checks the zone file exists before `date` runs and treats `<redacted>` as no name (both tested); new platform readers get a test for the tool's fallback output.

### LES-017 — A commit waits for check.sh's exit code, never a filtered view of its output (2026-11-28)
- **Context:** twice in one session a commit went in with a failing structure guard (a file at 401 lines; an OS tool named outside `platform/`), because `check.sh | grep "pass|fail"` showed the passing counts of one stage and hid the failing test's name.
- **Lesson:** a grep or tail over a check's output is a view, not a verdict; the exit status is the verdict.
- **Rule added:** run `bash scripts/check.sh > /dev/null 2>&1; echo $?` (or `&&` the commit onto it) before every commit; read the failure only when it is not 0.

### LES-018 — Claude Code's claude.ai connectors in a headless turn: what hides them, what waits for them (2026-12-10)
- **Context:** Keeper drives the person's own Claude Code (`claude -p`). Their claude.ai connectors (Google Calendar, Gmail…) never reached a keeper. Measured on this Mac: `--strict-mcp-config` hides every connector (0 tools; without it, 5 calendar tools); a headless run starts BEFORE the connectors connect, so the first turn has none unless `MCP_CONNECTION_NONBLOCKING=false`; `--tools` does not limit MCP tools, `--allowedTools` does (in the default permission mode an unlisted tool is refused: "you haven't granted it yet"), and `--disallowedTools` removes a server's tools from what the model is even offered. `claude mcp list` names every connector and its state without starting a model.
- **Lesson:** an allow-list means nothing under `bypassPermissions`; connectors belong only on turns in the default permission mode, with the allow-list naming each permitted tool and everything else (the service's write tools, every other server) disallowed, and the offered tool list checked on a real run (the init event's `tools`).
- **Rule added:** `connectors::for_turn` refuses acting turns; `connectors/tests.rs` pins that only reading tools are allowed, writes and other services are hidden, and every turn without a connector keeps `--strict-mcp-config`. A new connector is added as one catalogue row plus its test rows, and is proven with an init-event tool list before release.

### LES-019 — A change an AI proposes is made by a guard that compares the call, not by trusting the engine (2026-12-11)
- **Context:** Calendar changes (0.24 work). The engine must not write to the person's calendar on its own, and after Approve it must make exactly the approved change, not a variation of it (another time, an added guest, another event).
- **Lesson:** Claude Code passes its own environment to the hooks it runs, so a PreToolUse hook can be handed the approved call (`KEEPER_APPROVED_CALL`) and compare each call's tool name and input with it as JSON values (key order free). Proven live 2026-12-11 with Keeper's built binary as the hook: the approved call ran, a different one came back `is_error` with the hook's reason and never ran. The card is written by Keeper from the arguments, never from the engine's description of them, and lists every argument it does not name (visibility, repeats), so nothing the call sends is off the card.
- **Rule added:** A write to an outside service goes through `connectors::change`: proposal in JSON, card from the arguments, one-tool run under `--change-guard`. Never give a talking turn a writing tool.

### LES-020 — Erasing personal data covers what the running app holds, not only the store (2026-12-11)
- **Context:** removing a keeper erased its whole memory from the node (FIX-0072), but its reminders were also held by the running app's scheduler, which kept them by id with no notion of their keeper: an erased reminder still spoke that session, and with erase-and-keep a repeating one would have written itself back into the just-erased memory (FIX-0074).
- **Lesson:** an erasure is complete only when every live copy is stopped too: schedulers, timers, "last fired" slots, caches, waiting writes (the outbox). Stop the live copies BEFORE erasing the store, so nothing in flight writes back; and key live state by its owner so one owner's erase can't touch another's (two keepers' reminders shared an id).
- **Rule added:** every erase path (`keepers/erase.rs`) names the live holders it stops; a new holder of personal data in the running app gets a forget-by-owner call wired into erasure in the same commit.

### LES-021 — A bench step's limits are sized for a busy machine and fail by name (2026-12-11)
- **Context:** three release runs in one day stopped on bench steps outside the change (FIX-0073: graph creation refused, sealed step hanging; FIX-0075: the window send's 10 s limit), each passing when run again.
- **Lesson:** a release gate runs right after minutes of live tests and model turns; a step timed for an idle machine flakes there. A gate that flakes trains people to rerun until green, which hides a real failure.
- **Rule added:** every bench request has its own limit sized for a loaded machine, a readiness wait where the app may still be starting, and a failure that names the step; idempotent node calls are retried once (`dkg/client.rs` `call`). A traceback from a harness is a harness bug.

### LES-022 — Memory writes are judged by where the words came from, not by the prompt (2026-12-11)
- **Context:** the mind's "remember" list was trusted because the prompt asked for "facts the person just told you"; a live run showed a handed file's contents stored as facts about the person when they said "remember what matters in it".
- **Lesson:** anything persisted as the person's own (facts, preferences, forgets) is grounded in code against the person's own words whenever the turn read outside material; a prompt sentence is a preference, the grounding check is the rule (same shape as LES-015's deterministic copy rules).
- **Rule added:** `assistant::grounding` is the gate for every new kind of lasting memory write; a new outside source (a connector, a tool) counts toward `read_outside` in `turn.rs`.

### LES-023 — A test's "soon" must be further ahead than the precision it is stored in (2026-12-11)
- **Context:** the forgotten-keeper reminder test scheduled "now + 300 ms", but due times are written in whole seconds, so it sometimes rounded into the past and fired before the step under test ran (FIX-0084). An earlier cycle misread it as a slow machine and lengthened the wait, which could never help.
- **Lesson:** before calling a timing test "flaky", print the failing values (the check's filter had hidden them) and check the stored precision of every time it builds; a wait cannot fix a time that is already past.
- **Rule added:** none beyond the guard test (`a_due_time_is_written_in_whole_seconds`); scripts/check.sh already names a failing test, read its left/right before guessing.

### LES-024 — The check decides the commit; an evidence line quotes an exit code really checked (2026-12-11)
- **Context:** FIX-0100's first commit (4d35dea) was made by a command that ran `scripts/check.sh; git commit …`: the size guard was red (actions.rs counted at 401 lines) and the commit and push went ahead anyway, with a message saying "scripts/check.sh exit 0". Main was red until 70ecc92 minutes later.
- **Lesson:** a check that runs beside the commit does not gate it; and a commit message's evidence is only true if the exit code it quotes was read before writing it.
- **Rule added:** run `scripts/check.sh && git commit … && git push …` (or test `$?` first); write "check.sh exit 0" only after seeing it. Foreman record LES-121.

### LES-025 — A verb that means "it" goes through the one resolver (2026-12-11)
- **Context:** FIX-0097, FIX-0100 and FIX-0102 were three bugs of one class: each reminder verb decided for itself which reminder "it" was, from a different snapshot.
- **Lesson:** when several commands share a pronoun, the pronoun is one function with a table test over every command against every state; a new state or verb is a new row, never a new private rule.
- **Rule added:** reminder verbs use `recent::it` only; `clock_every_verb_means_the_right_reminder_in_every_state` gains a row for each new state or verb.

### LES-026 — The loop verifier runs on the branch, before main (2026-12-11)
- **Context:** 577651c reached main with a fix in the wrong one of two identical code blocks; only the verifier run after the push caught it. Main is what Keeper releases from.
- **Lesson:** a review after the push protects nothing that was already pushed; and a text replacement whose old text appears twice silently edits the wrong place.
- **Rule added:** commit, push the branch, run the fresh verifier on the branch, then push to main; scripted replacements assert their old text occurs exactly once.
