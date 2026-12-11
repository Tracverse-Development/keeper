//! The scene cache: a Stage answer kept on the DKG under its question, so asking again (or
//! clicking a card whose scene was pre-built in the background) opens instantly. One
//! `desk:CachedScene` asset per normalised question, keyed by a hash of it; looking one up is a
//! single bounded query on that key (a validated hex id, never the person's words).

use crate::dkg::ontology::{entity, pred, ASSISTANT};
use crate::dkg::{AssetBuilder, Layer, Quad};
use crate::kernel::slug::short_hash;
use crate::kernel::Result;
use crate::stage::Panel;

use super::records::Record;
use super::Memory;

/// Case, spacing and final punctuation don't make a different question. The key also carries a
/// hash of the Stage's lesson rules, so a lesson cached under older rules is never replayed after
/// the rules improve (scenario bench 2026-11-26: a stale lesson came back "from memory").
pub fn key(question: &str) -> String {
    let norm = question.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches(['.', '!', '?']).to_lowercase();
    short_hash(&format!("{norm}\u{0}{}", rules_version()), 16)
}

/// A short fingerprint of the rules lessons are made under.
fn rules_version() -> &'static str {
    static VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    VERSION.get_or_init(|| short_hash(crate::stage::RULES, 8))
}

/// Only lessons and panel follow-ups are kept and replayed: the same explanation is right next
/// week too, while "what's on today" or "how's my computer" must be answered fresh.
pub fn cacheable(question: &str) -> bool {
    let q = question.trim_start().to_lowercase();
    const LESSONS: [&str; 9] = ["about \"", "explain", "teach me", "what is ", "what are ", "how does ", "how do ", "show me how", "why does "];
    const FRESH: [&str; 8] = ["today", "tomorrow", "now", "latest", "this week", "my ", "weather", "news"];
    LESSONS.iter().any(|p| q.starts_with(p)) && (q.starts_with("about \"") || !FRESH.iter().any(|w| q.contains(w)))
}

/// Whether this turn's visual answer is kept under its question: a cacheable question, and the
/// turn taught or forgot nothing (DESK-ERASE-002: a kept scene holds the question's words, and a
/// question that taught a fact must not outlive the person's "forget that").
pub fn keeps_scene(question: &str, taught_or_forgot: bool) -> bool {
    !taught_or_forgot && cacheable(question)
}

/// The asset-name prefix every kept scene starts with (what a forget erases).
pub const SCENE_PREFIX: &str = "desk-scene-";

/// The asset-name prefix of every kept version of the scene under `key` (`CachedScene::asset_name`).
pub fn asset_prefix(key: &str) -> String {
    format!("{SCENE_PREFIX}{key}-")
}

/// The follow-up the window sends when a card is clicked (`focusQuestion(cardWhat(..))` in
/// `src/kernel/panel-spec.ts` and `src/stage/focus.ts`; `structure.test.ts` keeps them equal).
pub fn card_question(panel_title: &str, card_title: &str) -> String {
    format!("About \"{panel_title}\": explain the card {card_title}. Show it step by step in a panel if that helps.")
}

#[derive(Debug, Clone)]
pub struct CachedScene {
    pub key: String,
    pub question: String,
    pub reply: String,
    pub panels: Vec<Panel>,
    pub at: String,
}

impl CachedScene {
    /// The scene to keep for this question (None when it showed nothing).
    pub fn new(question: &str, reply: &str, panels: &[Panel]) -> Option<CachedScene> {
        // "Switching to Tutor mode for this." was true the first time only: the kept scene holds
        // the answer itself (the bench showed a cached lesson announcing a switch that did not happen).
        let reply = without_switch(reply);
        (!panels.is_empty()).then(|| CachedScene { key: key(question), question: question.to_string(), reply: reply.to_string(), panels: panels.to_vec(), at: crate::kernel::time::now_iso() })
    }

    /// The reply to replay. Scenes kept before saves were cleaned still open with "Switching to
    /// Tutor mode for this.", and a replay switches nothing, so the line is dropped on the way out
    /// too (FIX-0033).
    pub fn replay_reply(&self) -> &str {
        without_switch(&self.reply)
    }
}

/// The reply without a leading "Switching to … mode for this." line.
fn without_switch(reply: &str) -> &str {
    let r = reply.trim_start();
    if r.starts_with("Switching to ") {
        if let Some(end) = r.find(" mode for this.") {
            return r[end + " mode for this.".len()..].trim_start();
        }
    }
    reply
}

#[cfg(test)]
mod switch_tests {
    #[test]
    fn a_kept_scene_does_not_announce_a_switch() {
        assert_eq!(super::without_switch("Switching to Tutor mode for this. A rainbow forms…"), "A rainbow forms…");
        assert_eq!(super::without_switch("A rainbow forms…"), "A rainbow forms…");
        assert_eq!(super::without_switch("Switching to a new hobby is fun."), "Switching to a new hobby is fun.");
    }

    // FIX-0033: a scene saved before the save-side cleaning replays without the switch line.
    #[test]
    fn an_old_kept_scene_replays_without_the_switch() {
        let old = super::CachedScene { key: "k".into(), question: "Explain rainbows".into(), reply: "Switching to Tutor mode for this. Light bends in raindrops.".into(), panels: vec![], at: String::new() };
        assert_eq!(old.replay_reply(), "Light bends in raindrops.");
    }
}

impl Record for CachedScene {
    fn hot(&self) -> Option<super::hot::HotChange> {
        Some(super::hot::HotChange::Scene(self.clone()))
    }
    fn asset_name(&self) -> String {
        // A new version each time (finalized assets never change); the lookup takes the newest.
        format!("{}{}", asset_prefix(&self.key), short_hash(&self.at, 10))
    }
    fn quads(&self) -> Vec<Quad> {
        AssetBuilder::new(&entity("scene", &self.key))
            .a("desk:CachedScene")
            .text("desk:key", &self.key)
            .text(pred::SAID, &self.question)
            .text(pred::REPLIED, &self.reply)
            .text(pred::PANELS, &serde_json::to_string(&self.panels).unwrap_or_default())
            .link(pred::BY, ASSISTANT)
            .time(pred::AT, &self.at)
            .build()
    }
}

impl Memory {
    /// The cached scene for this exact question, if one was kept.
    pub async fn cached_scene(&self, question: &str) -> Result<Option<CachedScene>> {
        let k = key(question);
        // Hot memory knows every key kept in this graph: a new question costs no query.
        match super::hot::scene(self.hot_key(), &k) {
            super::hot::SceneLookup::Miss => return Ok(None),
            super::hot::SceneLookup::Hit(scene) => return Ok((!super::scene_marks::stale(self.hot_key(), &scene.at)).then_some(scene)),
            super::hot::SceneLookup::OnDkg | super::hot::SceneLookup::Unknown => {}
        }
        let sparql = format!(
            "PREFIX desk: <https://umojaark.com/ns/desk#> PREFIX prov: <http://www.w3.org/ns/prov#> \
             SELECT ?replied ?panels ?at WHERE {{ ?s a desk:CachedScene ; desk:key \"{k}\" ; desk:replied ?replied ; desk:panels ?panels ; prov:generatedAtTime ?at }} ORDER BY DESC(?at) LIMIT 1"
        );
        let rows = self.client().query(self.place(), &sparql, Layer::Working).await?;
        let scene = rows.into_iter().next().and_then(|r| {
            let panels = serde_json::from_str::<serde_json::Value>(r.get("panels")?).ok().map(|v| crate::stage::read(&v))?;
            (!panels.is_empty()).then(|| CachedScene { key: k.clone(), question: question.to_string(), reply: r.get("replied").cloned().unwrap_or_default(), panels, at: r.get("at").cloned().unwrap_or_default() })
        });
        // A scene made before the last forget is never served, though the node still holds it.
        let scene = scene.filter(|s| !super::scene_marks::stale(self.hot_key(), &s.at));
        if let Some(s) = &scene {
            super::hot::apply(self.hot_key(), super::hot::HotChange::Scene(s.clone()));
        }
        Ok(scene)
    }

    /// The keys of every scene kept in this graph (loaded into hot memory with recall's data).
    pub(super) async fn scene_keys(&self) -> Option<std::collections::HashSet<String>> {
        let sparql = "PREFIX desk: <https://umojaark.com/ns/desk#> SELECT DISTINCT ?k WHERE { ?s a desk:CachedScene ; desk:key ?k } LIMIT 5000";
        self.client().query(self.place(), sparql, Layer::Working).await.ok().map(|rows| rows.into_iter().filter_map(|r| r.get("k").cloned()).collect())
    }

    /// Keep a scene under its question, dated `started`: when its making began, so a scene
    /// made from facts read before a forget is no newer than that forget's mark.
    pub async fn cache_scene(&self, question: &str, reply: &str, panels: &[Panel], started: &str) {
        if let Some(mut scene) = CachedScene::new(question, reply, panels) {
            scene.at = started.to_string();
            self.write(&scene).await;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_key_follows_the_lesson_rules() {
        assert_eq!(super::key("Explain rainbows."), super::key("explain   rainbows"));
        assert_ne!(super::key("Explain rainbows"), crate::kernel::slug::short_hash("explain rainbows", 16), "old keys (no rules fingerprint) never match");
    }

    #[test]
    fn the_same_question_is_the_same_key() {
        assert_eq!(super::key("Explain addition."), super::key("  explain   ADDITION "));
        assert_ne!(super::key("explain addition"), super::key("explain subtraction"));
        assert_eq!(super::key(&super::card_question("The four building blocks", "Addition")).len(), 16);
    }

    // DESK-ERASE-002: a turn that taught or forgot a fact is never kept, whatever it asked.
    #[test]
    fn a_turn_that_taught_a_fact_is_never_kept() {
        use super::{asset_prefix, key, keeps_scene, CachedScene};
        use crate::memory::records::Record;
        assert!(keeps_scene("Explain photosynthesis", false));
        assert!(!keeps_scene("Explain photosynthesis", true));
        assert!(!keeps_scene("What's on today", false));
        let scene = CachedScene { key: key("Explain photosynthesis"), question: "Explain photosynthesis".into(), reply: "ok".into(), panels: vec![], at: "2026-12-11T10:00:00Z".into() };
        assert!(scene.asset_name().starts_with(&asset_prefix(&key("Explain photosynthesis"))), "what forgetting erases is what was written");
    }

    #[test]
    fn only_lessons_are_replayed() {
        assert!(super::cacheable("Explain fractions visually"));
        assert!(super::cacheable(&super::card_question("Blocks", "Addition")));
        assert!(!super::cacheable("What is on today?"));
        assert!(!super::cacheable("Explain my calendar"));
        assert!(!super::cacheable("Brief me"));
    }
}
