/**
 * The shapes the Rust core sends and takes (serde camelCase), one source for the window. Re-exported
 * by `ipc.ts`, so callers import from there; split out to keep the bridge file small.
 */
import type { Timings } from './ipc-usage';
import type { KeeperVoice, RoleInfo, ZoneLook } from './ipc-studio';
import type { Panel } from './panel-spec';

/** An engine id from the core's catalogue (`brain/engines/mod.rs`): claude, codex, gemini, hermes, ollama, reflex. */
export type EngineId = string;
export type VoiceEngine = 'system' | 'elevenlabs';

/** One keeper: its own look, mind and domain, remembering in its own Context Graph. */
export interface WornPart {
  part: string;
  effects?: Record<string, number | string>;
  /** The wardrobe item it was put on from (`part:…`, `stock:…`, `kit:…`, `official:…`). */
  item?: string;
  /** Filled in by the core (never sent back): the item's rarity, and its set while three pieces glow. */
  rarity?: string;
  set?: string;
  colour?: string; // The swatch it is worn in (`kit/colours.rs`), applied to `effects`; absent = its own colours.
}

export interface KeeperProfile {
  id: string;
  name: string;
  /** Its body: a species id ("robot", "puppy"). */
  skin: string;
  /** Its job: a role id ("system", "companion"). */
  role: string;
  /** Its personality: a soul id. */
  soul: string;
  wearables: WornPart[];
  graphId: string;
  brain: EngineId;
  model: string;
  /** Colour and material per paint zone (`kit/look.rs`); absent = the species' own colours. */
  look?: Record<string, ZoneLook>;
  /** Idle habits, 0 (never) to 3 (often); absent = the species' defaults. */
  habits?: Record<string, number>;
  /** Its own voice; absent = the app-wide voice in Settings. */
  voice?: KeeperVoice;
  /** How it shows answers: balanced, explainer, brief, chat (absent = balanced). */
  style?: string;
  /** The person turned its simulated mood off. */
  feelingsOff?: boolean;
  /** The official set it changes into in each mode (mode id → set id; `kit/loadout.rs`). */
  loadouts?: Record<string, string>;
  /** What it wore before a loadout went on (put back in a mode without one). */
  homeOutfit?: WornPart[];
}

/** What erasing a keeper's whole memory did (`keepers_erase_memory`): records erased, waiting writes dropped, records left (0 when it resolves). */
export interface EraseReport { erased: number; droppedWaiting: number; left: number }

export interface KeeperList {
  keepers: KeeperProfile[];
  active: string;
  roles: RoleInfo[];
}

/** A soul: WHO a keeper is (personality). Built in, or the person's own (on the DKG). */
export interface Soul {
  id: string;
  name: string;
  summary: string;
  traits: string[];
  tone: string;
  humor: number;
  formality: number;
  emoji: boolean;
  catchphrases: string[];
  greeting: string;
  pokeLines: string[];
  patLines: string[];
  rules: string[];
  builtin: boolean;
}

export interface PartInfo {
  id: string;
  name: string;
  slot: string;
  species: string[];
  effects: { key: string; kind: 'number' | 'color'; min: number; max: number }[];
}

export interface Variant extends WornPart {
  id: string;
  name: string;
  oneOfAKind?: boolean;
}

export interface KitCatalog {
  species: { id: string; name: string; slots: string[] }[];
  parts: PartInfo[];
  roles: RoleInfo[];
  souls: Soul[];
  variants: Variant[];
}

export interface Imported {
  kind: 'soul' | 'variant' | 'keeper';
  name: string;
  keeper: string | null;
}

export interface SystemLoad {
  cpu: number;
  memory: number;
}

export interface KeeperSaved {
  list: KeeperList;
  announcement: string | null;
}

export type KeeperChange = Partial<Pick<KeeperProfile, 'name' | 'skin' | 'brain' | 'model' | 'role' | 'soul' | 'wearables' | 'look' | 'habits' | 'voice' | 'style'>> & {
  /** Turn the keeper's simulated mood off (or back on), in every mode. */
  feelingsOff?: boolean;
} & {
  /** True: go back to the app-wide voice. */
  appVoice?: boolean;
};

export interface Settings {
  setupComplete: boolean;
  nodeHome: string;
  keepers: KeeperProfile[];
  activeKeeper: string;
  agentActions: boolean;
  voice: string;
  voiceEngine: VoiceEngine;
  elevenVoiceId: string;
  alwaysListening: boolean;
  wakeWord: boolean;
  /** While always listening, the person may interrupt the keeper by speaking. */ talkOver?: boolean;
  talkShortcut: string;
  /** Answer visually on the Stage by default. */
  visual: boolean;
  /** Prepare the next scenes (each card of a lesson) in the background. */
  prefetchScenes: boolean;
  /** The quick helper model for prepared scenes and panel follow-ups ("" = off). */
  fastModel: string;
  /** Show the plan and wait for Approve before acting on the computer. */
  askBeforeActing: boolean;
  /** Short conversational turns go to the quick helper model. */
  quickReplies: boolean;
  /** The name and https link put on packs the person shares (absent = none). */
  makerName?: string; makerLink?: string;
  /** The monthly limit on cloud minds, in dollars (absent or 0 = none). */
  monthlyCapUsd?: number;
  autoUpdate: boolean;
  /** Minutes before a calendar event for the keeper's heads-up (0 = off; 5, 10, 15 or 30). */ headsUpMinutes: number;
  /** The morning brief's time of day ("07:30"); absent or "" = only on opening and when asked. */ briefAt?: string;
  /** The evening brief's time of day ("21:00"); absent or "" = off. */ eveningAt?: string;
  /** Travel minutes for the "time to leave" heads-up before an event with a place (0 = off). */ leaveMinutes?: number;
  /** Say when a download finishes. */ downloadHeadsUp: boolean;
  /** Services from the person's Claude account a keeper may use (switched on in Settings, Connections). */ connectors?: string[];
}

export interface ModelOption {
  id: string;
  name: string;
}

export type QuestionParam = 'days' | 'category' | 'chat' | 'skill';

export interface QuestionInfo {
  id: string;
  title: string;
  group: string;
  params: QuestionParam[];
}

export interface Answer {
  trace: QueryTrace;
  rows: Record<string, string>[];
}

export interface FolderAccess {
  folder: string;
  granted: boolean;
}

/** Controlling this Mac (setup): Automation of System Events (null until asked) and Screen Recording. */
export interface ControlAccess {
  automation: boolean | null;
  screen: boolean;
  supported: boolean;
}

export interface ShortcutStatus {
  shortcut: string;
  registered: boolean;
}

export interface EngineStatus {
  id: EngineId;
  label: string;
  blurb: string;
  place: 'device' | 'cloud';
  canAct: boolean;
  available: boolean;
  problem: string | null;
  models: ModelOption[];
}

export interface ElevenVoice {
  id: string;
  name: string;
}

export interface PhoneStatus {
  on: boolean;
  url: string;
  qr: string;
}

export interface UpdateStatus {
  current: string;
  installed: string | null;
}

export interface AgentStep {
  tool: string;
  detail: string;
}

export interface NodeStatus {
  name: string;
  version: string;
  networkName: string;
  peerId: string;
}

export interface FoundNode {
  home: string;
  port: number;
  status: NodeStatus;
}

export interface Scan {
  node: FoundNode | null;
  silentNodes: string[];
  ollamaModels: string[];
  hermesInstalled: boolean;
  voiceHelper: boolean;
  computerName: string;
}

export interface GraphReady {
  graphId: string;
  uri: string;
  profileUal: string;
  merkleRoot: string;
  verified: boolean;
  queryMs: number;
}

export interface Fact {
  id: string;
  text: string;
  category: string;
  at: string;
  /** Everyday words for what it is about, added when it was learned (absent on older facts). */
  topics?: string[];
  /** The mode whose working memory it belongs to (absent: personal, every mode). */
  mode?: string;
}

export interface Turn {
  id: string;
  said: string;
  replied: string;
  mind: string;
  at: string;
  chat: string;
  /** The Stage panels this turn showed (its scene). */
  panels?: Panel[];
  /** The mode it was in (a chat reopens in its mode). */
  mode?: string;
}

export interface ActionRecord {
  id: string;
  skill: string;
  input: string;
  outcome: string;
  succeeded: boolean;
  at: string;
}

export interface Reminder {
  id: string;
  text: string;
  dueAt: string;
  at: string;
  /** How it repeats: daily, weekdays, weekly (absent: once). */
  repeat?: string;
}

export interface QueryTrace {
  label: string;
  sparql: string;
  rows: number;
  ms: number;
  layer: string;
}

export interface WriteReceipt {
  name: string;
  ual: string;
  status: string;
  queued: boolean;
}

export interface MindUsed {
  id: EngineId;
  label: string;
  local: boolean;
  fellBack: string | null;
}

export interface Outcome {
  skill: string;
  input: string;
  summary: string;
  succeeded: boolean;
}

export interface TurnResult {
  keeper: string;
  /** The mode that answered (it may have switched from the chat's mode). */
  mode?: string;
  /** True when this turn moved the chat to another mode. */
  switched?: boolean;
  chat: string;
  reply: string;
  mind: MindUsed;
  learned: Fact[];
  forgotten: Fact[];
  /** What the keeper knew about the person when it answered (absent on turns rebuilt from history). */
  used?: Fact[];
  actions: Outcome[];
  /** What to show on the Stage (validated by the core). */
  panels: Panel[];
  steps: AgentStep[];
  traces: QueryTrace[];
  writes: WriteReceipt[];
  memoryOffline: boolean;
  /** How long the turn took (absent on turns rebuilt from history). */
  timings?: Timings;
}

export interface Counts {
  facts: number;
  turns: number;
  actions: number;
  reminders: number;
  waiting: number;
}

export interface Overview {
  graphId: string;
  node: NodeStatus | null;
  counts: Counts;
  facts: Fact[];
  turns: Turn[];
  actions: ActionRecord[];
  reminders: Reminder[];
  traces: QueryTrace[];
}

export type SettingsChange = Partial<Pick<Settings, 'agentActions' | 'voice' | 'voiceEngine' | 'elevenVoiceId' | 'alwaysListening' | 'wakeWord' | 'talkOver' | 'talkShortcut' | 'autoUpdate' | 'visual' | 'prefetchScenes' | 'fastModel' | 'askBeforeActing' | 'quickReplies' | 'monthlyCapUsd' | 'headsUpMinutes' | 'briefAt' | 'eveningAt' | 'leaveMinutes' | 'downloadHeadsUp'>> & { /** The maker's [name, link] for shared packs; an empty name clears both. */ maker?: [string, string] };

export type Phase = 'recalling' | 'thinking' | 'acting' | 'redirected' | 'remembering' | 'done';

/** What a panel action changed (`stage_action`). */
export interface ActionDone {
  /** Right quiz answers in a row, after a quiz answer. */
  streak: number;
}

/** Calendar and contacts on this Mac (`pim_access`). */
export type PimAccessState = 'allowed' | 'denied' | 'notasked' | 'unsupported';
export interface PimAccess {
  calendar: PimAccessState;
  contacts: PimAccessState;
}

/** A scene the person pinned (on the keeper's graph; `scenes_pinned`). */
export interface PinnedScene {
  id: string;
  title: string;
  panels: import('./panel-spec').Panel[];
  at: string;
}
