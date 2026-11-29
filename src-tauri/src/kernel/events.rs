//! The names of every event the core sends to the window. One list, so the window's
//! `src/kernel/ipc.ts` and the core can never drift (`src-tauri/tests` and the TS mirror).

/// A turn's progress: recalling from the DKG, thinking, acting, remembering.
pub const ASSISTANT_PHASE: &str = "assistant://phase";
/// Something the assistant says on its own (a reminder that came due).
pub const ASSISTANT_SAYS: &str = "assistant://says";
/// A brief is due by itself (`sdk::packs::day::schedule`): `{ kind: "morning" | "evening" }`.
pub const BRIEF_DUE: &str = "brief://due";
/// A routine's trigger fired (`sdk::packs::routine_triggers`): `{ keeper, name, why }`; the window runs it.
pub const ROUTINE_DUE: &str = "routine://due";
/// Testing only (KEEPER_TEST_LINK): a message for the window to send as if typed: `{ text }`.
pub const TEST_SEND: &str = "test://send";
/// The voice helper's events (ready, level, partial, final, speech-start, word, speech-end, error).
pub const VOICE_EVENT: &str = "voice://event";
/// A spoken command that passed the wake word (always-listening mode).
pub const VOICE_COMMAND: &str = "voice://command";
/// Installer progress lines (installing a node, creating the graph).
pub const SETUP_PROGRESS: &str = "setup://progress";
/// A write reached the DKG (the character pulses its memory halo).
pub const MEMORY_WRITTEN: &str = "memory://written";
/// A turn that came from the phone link (the window shows it).
pub const PHONE_TURN: &str = "phone://turn";
/// A newer version was installed; restart to use it.
pub const APP_UPDATE: &str = "app://update";
/// A turn finished (the talk window shows the reply).
pub const ASSISTANT_REPLY: &str = "assistant://reply";
/// A Stage panel the engine just finished writing (streamed before the answer is complete).
pub const STAGE_PANEL: &str = "stage://panel";
/// The spoken reply, ready before the whole answer (the window starts speaking at once).
pub const EARLY_REPLY: &str = "assistant://early-reply";
/// New words of the reply as it is written (the chat types them live).
pub const REPLY_DELTA: &str = "assistant://reply-delta";
/// A turn moved to another mode to answer: { keeper, mode }. The mode picker follows at once,
/// before the answer is finished, so a message sent meanwhile goes in the new mode.
pub const MODE_SWITCHED: &str = "assistant://mode-switched";
/// A keeper reached a new level: { keeper, level, from, unlocked: [Unlock] } (`kit::levels::check_level_up`).
pub const LEVEL_UP: &str = "keeper://level-up";
/// Keeper's browser changed: `browser::BrowserState` ({ open, url }).
pub const BROWSER_STATE: &str = "browser://state";
/// A page in Keeper's browser wants a password: { field, label, host }; the window opens its secure box.
pub const BROWSER_PASSWORD: &str = "browser://password";
/// Keeper's file viewer opens at a path: { path } (`explorer::show`).
pub const FILES_SHOW: &str = "files://show";
