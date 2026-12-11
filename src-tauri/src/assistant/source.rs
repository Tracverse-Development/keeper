//! Where a turn's answer comes from: a Chain of Responsibility, cheapest first.
//! 1. instant    an ability the person's words ask for, run with no AI (`sdk::instant`: find my
//!               file, open a folder, the brief, my facts, my battery)
//! 2. the scene cache  this exact question was answered (or prepared in the background) before
//! 3. `approval`  the keeper would act on the computer: show the plan, wait for Approve
//! 4. the engine  the keeper's brain; panel follow-ups use the quick helper model when set

use serde_json::json;
use tauri::Emitter;

use crate::brain::{self, Context, MindUsed, Progress, Thought};
use crate::sdk::{ActionRequest, Cx};
use crate::kernel::events;
use crate::kernel::settings::KeeperProfile;
use crate::memory::Memory;
use crate::state::AppState;

use super::{approval, handoff};

/// Follow-ups sent by pointing at a panel (`focusQuestion` in the window) start like this.
const FOLLOW_UP: &str = "About \"";

pub(super) struct Answer {
    pub thought: Thought,
    pub mind: MindUsed,
    /// Came from the scene cache (do not cache it again).
    pub cached: bool,
    /// The turn moved to another mode to answer (its id): the chat is in that mode now.
    pub switched: Option<String>,
}

fn mind(id: &str, label: &str) -> MindUsed {
    MindUsed { id: id.into(), label: label.into(), local: true, fell_back: None }
}

/// The answer, in the chat's mode; when the engine says the request belongs to another mode, the
/// turn moves there once (its brief, skills and tools) and that mode answers. The person hears
/// "Switching to … mode for this." first (founder 2026-11-26: modes are locked to their scope).
/// A quick question is only borrowed: answered by that mode quietly, the chat stays (`handoff`).
/// `at_the_mac`: asked at this Mac, not over the phone link (an instant ability's `Cx`).
#[allow(clippy::too_many_arguments)]
pub(super) async fn find(app: &tauri::AppHandle, state: &AppState, memory: &Memory, keeper: &KeeperProfile, ctx: &Context, chat: &str, approved: bool, at_the_mac: bool, progress: &(dyn Fn(Progress) + Sync)) -> Answer {
    // The first answer's own "Switching to …" words are held: whether to say them is decided below.
    let hold = handoff::HoldSwitchLine::new(progress);
    let answer = answer_in(app, state, memory, keeper, ctx, chat, approved, at_the_mac, &|p| hold.feed(p)).await;
    let Some(target) = answer.thought.switch_mode.clone().filter(|m| m != &keeper.role && crate::keepers::kit::roles::exists(m) && super::child_mode(m, crate::kernel::child_lock::on()) == *m) else {
        hold.release();
        return answer;
    };
    let role = crate::keepers::kit::roles::get(&target);
    let quiet = handoff::borrows_quietly(&ctx.said, &role);
    // The window's picker (and the mode its next message is sent in) follows now, not when the
    // answer is done: a message typed meanwhile was sent in the old mode and switched again.
    let announce = || {
        let _ = app.emit(events::MODE_SWITCHED, json!({ "keeper": keeper.id, "mode": target }));
    };
    if !quiet {
        announce();
        progress(Progress::ReplyText(handoff::announcement(&role.title)));
    }
    let moved = KeeperProfile { role: target.clone(), ..keeper.clone() };
    let base = super::turn::base_context(state, &moved, &ctx.said);
    let ctx = Context { facts: ctx.facts.clone(), recent: ctx.recent.clone(), elsewhere: ctx.elsewhere.clone(), attached: ctx.attached.clone(), may_act: base.may_act && ctx.attached.is_none(), ..base };
    // A real switch: the new mode's early reply carries the announcement too, so it is the same
    // words as the finished reply and is not spoken a second time.
    let opened = |p: Progress| match p {
        Progress::Reply(text) if !quiet => progress(Progress::Reply(handoff::announced(&role.title, &text))),
        other => progress(other),
    };
    let mut next = answer_in(app, state, memory, &moved, &ctx, chat, approved, at_the_mac, &opened).await;
    next.thought.switch_mode = None;
    if quiet {
        if !handoff::is_real_work(&next.thought) {
            return next;
        }
        announce();
        next.thought.reply = handoff::moved_after(&role.title, &next.thought.reply);
    } else {
        next.thought.reply = handoff::announced(&role.title, &next.thought.reply);
    }
    next.switched = Some(target);
    next
}

#[allow(clippy::too_many_arguments)]
async fn answer_in(app: &tauri::AppHandle, state: &AppState, memory: &Memory, keeper: &KeeperProfile, ctx: &Context, chat: &str, approved: bool, at_the_mac: bool, progress: &(dyn Fn(Progress) + Sync)) -> Answer {
    // A message that came with material (a dropped file) is about that material: the mind reads
    // it. No instant answer, no cached scene (the same words about another file differ).
    // Testing only (KEEPER_TEST_LINK): "/run <ability> <input>" runs that ability with no mind.
    if let Some(request) = super::test_drive::forced(&ctx.said) {
        let thought = Thought { actions: vec![request], ..Thought::default() };
        return Answer { thought, mind: mind("test", "Test drive (no AI)"), cached: false, switched: None };
    }
    let fresh = ctx.attached.is_some();
    if !fresh {
        if let Some(thought) = instant(app, state, memory, keeper, &ctx.said, at_the_mac).await {
            return Answer { thought, mind: mind("instant", "Instant answer (no AI)"), cached: false, switched: None };
        }
    }
    if ctx.said.starts_with(FOLLOW_UP) {
        super::prefetch::wait_if_preparing(&ctx.said).await;
    }
    let style = brain::styles::get(&ctx.style);
    if !fresh && ctx.visual && !ctx.may_act && style.id == brain::styles::DEFAULT && crate::memory::scene_cache::cacheable(&ctx.said) {
        if let Ok(Some(scene)) = memory.cached_scene(&ctx.said).await {
            for p in &scene.panels {
                progress(Progress::Panel(p.clone()));
            }
            // A replay never claims a switch (`replay_reply`): the turn stays in the chat's mode.
            let thought = Thought { reply: scene.replay_reply().to_string(), panels: serde_json::to_value(&scene.panels).unwrap_or_default(), ..Thought::default() };
            return Answer { thought, mind: mind("cache", "From memory (instant)"), cached: true, switched: None };
        }
    }
    let settings = state.settings();
    let can_act = brain::engines::spec(&keeper.brain).is_some_and(|s| s.can_act);
    let mode = crate::keepers::kit::roles::get(&keeper.role);
    // A question that only looks goes straight to a read-only look: one engine call, not a plan
    // and then a look (nothing changes, so there is nothing to approve).
    if ctx.may_act && ctx.can_act && can_act && !approved && super::intent::only_looks(&ctx.said) {
        // First words at once (typed and spoken); the look's own answer replaces them when done.
        let opening = super::approval::opening_line(&ctx.said);
        progress(Progress::ReplyText(opening.clone()));
        progress(Progress::Reply(opening));
        // A health or network question shows its live dashboard at once, while the look runs.
        if let Some(live) = approval::live_panel_for(&ctx.said) {
            progress(Progress::Panel(live));
        }
        let quiet = |p: Progress| if matches!(p, Progress::Step(_) | Progress::Redirected(_)) { progress(p) };
        return approval::look(keeper, ctx, &quiet).await;
    }
    if ctx.may_act && can_act && mode.may_act() && settings.ask_before_acting && !approved {
        return approval::plan(state, keeper, ctx, chat, progress).await;
    }
    // Pointing at a panel, or a short conversational turn, goes to the quick helper model when
    // one is set: about 1 s to the first words against about 2 s (measured 2026-11-25).
    let quick_turn = ctx.said.starts_with(FOLLOW_UP) || (settings.quick_replies && conversational(&ctx.said));
    // A tutor teaches with panels every turn: never the quick model.
    let quick = !settings.fast_model.is_empty() && keeper.brain == "claude" && quick_turn && !ctx.may_act && style.quick && mode.tools != crate::keepers::kit::roles::Tools::Web && mode.id != "tutor";
    let thinker = if quick { KeeperProfile { model: settings.fast_model.clone(), ..keeper.clone() } } else { keeper.clone() };
    // This month's spending limit is reached: the turn stays on this computer, and says so.
    if let Some(local) = within_limit(&thinker, settings.monthly_cap_usd).await {
        let (thought, mut mind) = brain::think(&local, ctx, progress).await;
        mind.fell_back = Some(LIMIT_REACHED.into());
        return Answer { thought, mind, cached: false, switched: None };
    }
    let (thought, mut mind) = brain::think(&thinker, ctx, progress).await;
    // Taken as conversation, but the engine says it is computer work: run it again with tools
    // (through the plan when the person wants to approve first).
    if thought.needs_computer && !fresh && ctx.can_act && !ctx.may_act && can_act {
        let acting = Context { may_act: true, ..ctx.clone() };
        // The live text so far ("Let me take a look.") stays; the real answer follows it.
        progress(Progress::ReplyText(" ".into()));
        if settings.ask_before_acting && mode.may_act() {
            return approval::plan(state, keeper, &acting, chat, progress).await;
        }
        let (thought, mind) = brain::think(keeper, &acting, progress).await;
        return Answer { thought, mind, cached: false, switched: None };
    }
    if quick && mind.id == "claude" {
        mind.label = format!("{} (quick)", mind.label);
    }
    // A change to the person's calendar (or another connected service) waits for their Approve.
    approval::offer_change(state, keeper, ctx, chat, Answer { thought, mind, cached: false, switched: None })
}

/// Step 1: the abilities the person's words ask for, with no mind (`understand`: the words as
/// said, a follow-up, a near miss, or a chain), or None. An `Instant::Also` ability is handed to
/// the turn like a request from the mind (the mode's rules apply and it is recorded as a
/// `desk:Action`); an `Instant::Only` one is run here, and its sentences and panels are the answer.
async fn instant(app: &tauri::AppHandle, state: &AppState, memory: &Memory, keeper: &KeeperProfile, said: &str, at_the_mac: bool) -> Option<Thought> {
    // "Hi Nova, remind me in 10 minutes to stretch": the ask without the greeting (FIX-0068).
    let said = crate::sdk::instant::addressed(said, &keeper.name);
    let asks = super::understand::asked(said, &crate::keepers::kit::roles::get(&keeper.role), &keeper.id)?;
    // "What's on my calendar?" goes to the mind when it reads the person's Google Calendar.
    if asks.iter().any(|(ability, _)| crate::connectors::steps_aside(&keeper.role, &keeper.brain, ability.id)) {
        return None;
    }
    let cx = Cx { app, memory, reminders: &state.reminders, keeper: &keeper.id, at_the_mac };
    let mut thought = Thought::default();
    let mut replies = Vec::new();
    for (ability, input) in asks {
        let request = ActionRequest { skill: ability.id.into(), input };
        if !ability.instant.only() {
            thought.actions.push(request);
            continue;
        }
        let outcome = crate::sdk::run(&request, &cx).await;
        super::understand::note(&keeper.id, said, &request.skill, &request.input);
        replies.push(outcome.summary);
        thought.core_panels.extend(outcome.panels);
    }
    thought.reply = replies.join(" ");
    Some(thought)
}

/// Why a turn stayed on this computer (shown under the answer).
pub const LIMIT_REACHED: &str = "this month's spending limit is reached";

/// When this month's spending limit is reached and `keeper` thinks in the cloud: the keeper
/// to think with instead (a local model when one is installed, else the built-in mind).
/// None = no limit applies; think as usual.
async fn within_limit(keeper: &KeeperProfile, cap: f64) -> Option<KeeperProfile> {
    let cloud = brain::engines::spec(&keeper.brain).is_some_and(|s| s.place != brain::engines::Place::Device);
    if !cloud || !crate::kernel::usage::over(cap) {
        return None;
    }
    Some(match brain::engines::ollama::models().await.into_iter().next() {
        Some(model) => KeeperProfile { brain: "ollama".into(), model, ..keeper.clone() },
        None => KeeperProfile { brain: "reflex".into(), model: String::new(), ..keeper.clone() },
    })
}

/// A short conversational turn: not a lesson, a comparison or anything to build. These words
/// keep a turn on the keeper's own model, where depth matters more than speed.
pub fn conversational(said: &str) -> bool {
    // "Why are leaves green?" is a lesson question, not small talk (scenario bench 2026-11-26).
    const DEEP: [&str; 21] = ["explain", "teach", "show me", "compare", "analy", "plan ", "write ", "draft", "code", "step by step", "visual", "diagram", "lesson", "quiz", "why ", "how does", "how do ", "how can", "how come", "what makes", "go back"];
    let s = said.to_lowercase();
    s.chars().count() <= 160 && !DEEP.iter().any(|w| s.contains(w))
}

#[cfg(test)]
mod tests {
    #[test]
    fn quick_turns_are_short_and_conversational() {
        assert!(super::conversational("What's my sister's name?"));
        assert!(super::conversational("Remind me to call Maya at 5"));
        assert!(!super::conversational("Explain fractions to me"));
        assert!(!super::conversational("Compare the iPhone and the Pixel"));
        assert!(!super::conversational("Why are leaves green and not black?"), "a lesson follow-up");
        assert!(super::conversational("How are you?"), "a greeting stays quick");
        assert!(!super::conversational(&"tell me a story ".repeat(20)));
    }
}
