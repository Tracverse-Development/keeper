//! Forgetting a fact for good (DESK-ERASE-001): the fact leaves the node (`erase_fact`) and so do
//! the words that taught it. A fact learned since 0.27 links the turn and chat it came from
//! (`Fact::from_turn`); that turn is written again with its words and scene cleared, in its place
//! in the chat, and a chat named after that turn's words is renamed. Only the person's own
//! "forget" does this (spoken, the Forget button, the memory screen): a fact replaced by a newer
//! one (`replace_stale`, a move to a new city) keeps the conversation as it was.

use super::records::{Fact, Record, Turn};
use super::{Memory, WriteReceipt};
use crate::kernel::Result;

/// What a cleared turn says in place of the person's words and the reply.
pub const FORGOTTEN_SAID: &str = "(You asked me to forget what was said here.)";
pub const FORGOTTEN_REPLIED: &str = "(Forgotten.)";

impl Turn {
    /// This turn with its words and scene cleared, kept in its place in the chat (same id, time,
    /// chat and mode), so a forgotten fact's words leave the conversation too.
    pub fn forgotten(&self) -> Turn {
        Turn { said: FORGOTTEN_SAID.into(), replied: FORGOTTEN_REPLIED.into(), panels: vec![], ..self.clone() }
    }
}

/// Said when a forgotten fact is older than the link to the chat that taught it: that chat's
/// words cannot be found without guessing by words, so the person is told how to remove them
/// (in chat by the reply, and by the Forget button and memory screen: DESK-ERASE-003).
pub const OLDER_CHATS: &str = "An older chat from before I kept track of where I learned things may still mention it; you can delete that chat from your chats list.";

/// The name a chat gets when the turn it was named after is cleared.
pub const FORGOTTEN_TITLE: &str = "A chat with something forgotten";

impl Fact {
    /// Whether the chat turn that taught this fact is known (facts from 0.27 on): forgetting it
    /// then clears that turn too; older facts' chat lines stay (DESK-ERASE-002).
    pub fn turn_known(&self) -> bool {
        !self.from_turn.is_empty() && !self.from_chat.is_empty()
    }
}

impl Memory {
    /// Forget `fact` at the person's request: erase it, then clear the turn that taught it.
    /// The fact is gone either way; the turn is cleared when the node can be reached.
    pub async fn forget_fact(&self, fact: &Fact) -> WriteReceipt {
        let receipt = self.erase_fact(&fact.id).await;
        // A kept lesson may quote any fact it was given (recall, card prefetches), under any
        // question's key: the whole scene cache goes, and lessons are made again on demand.
        if let Err(e) = self.drop_scenes().await {
            crate::kernel::log::error("memory", &format!("cached scenes were not erased after a forget: {e}"));
        }
        if fact.turn_known() {
            if let Err(e) = self.clear_turn(&fact.from_chat, &fact.from_turn).await {
                crate::kernel::log::error("memory", &format!("a forgotten fact's turn was not cleared: {e}"));
            }
        }
        receipt
    }

    /// Forget the fact with this id at the person's request (the Forget button, the memory
    /// screen): its turn is found from the fact itself; an unknown id is erased all the same.
    /// Returns `OLDER_CHATS` when the chat that taught it can't be cleared (a fact from before
    /// the link), so the screen can say so; None when there is nothing more to tell.
    pub async fn forget_fact_id(&self, fact_id: &str) -> Option<&'static str> {
        match self.facts().await.ok().and_then(|(facts, _)| facts.into_iter().find(|f| f.id == fact_id)) {
            Some(fact) => {
                self.forget_fact(&fact).await;
                (!fact.turn_known()).then_some(OLDER_CHATS)
            }
            // The fact could not be read (node error, or not written yet): erase it by id, and
            // the scene cache goes all the same, since a lesson may have quoted it.
            None => {
                self.erase_fact(fact_id).await;
                if let Err(e) = self.drop_scenes().await {
                    crate::kernel::log::error("memory", &format!("cached scenes were not erased after a forget: {e}"));
                }
                // Nothing is known about where it was learned: claim nothing.
                None
            }
        }
    }

    /// Write turn `turn_id` of `chat` again with its words cleared (`Turn::forgotten`); when the
    /// chat was named after it (its first turn), the chat is renamed. False when the turn is gone.
    async fn clear_turn(&self, chat: &str, turn_id: &str) -> Result<bool> {
        let turns = self.chat_turns(chat).await?;
        let Some(turn) = turns.iter().find(|t| t.id == turn_id) else { return Ok(false) };
        let cleared = turn.forgotten();
        self.client().discard(self.place(), &cleared.asset_name()).await?;
        self.write(&cleared).await;
        if turns.first().is_some_and(|first| first.id == turn_id) {
            self.change_chat(chat, Some(FORGOTTEN_TITLE), None).await?;
        }
        Ok(true)
    }

    /// Erase every scene in the scene cache (DESK-ERASE-002): a lesson can quote a forgotten
    /// fact under any question's key, so none is kept. Hot memory forgets them first, so a failed
    /// discard can't serve a stale scene from memory.
    /// A forget that couldn't reach the node left kept scenes there: erase them now that the
    /// node is being read (DESK-ERASE-003). Costs nothing when no erase is owed.
    pub(super) async fn finish_owed_erase(&self) {
        if let Err(e) = self.finish_erase().await {
            crate::kernel::log::error("memory", &format!("cached scenes are still waiting to be erased: {e}"));
        }
    }

    /// Finish an erase a forget still owes (the health list's "Finish now"); nothing to do is Ok.
    /// The error says why it couldn't be finished, so the person is told, not only the log.
    pub async fn finish_erase(&self) -> Result<()> {
        if super::scene_marks::pending(self.hot_key()) {
            self.drop_scenes().await?;
        }
        Ok(())
    }

    /// The local mark (`scene_marks`) is set first: if the node can't be reached, scenes left
    /// there are still never served, and the next read of the node erases them (DESK-ERASE-003).
    async fn drop_scenes(&self) -> Result<()> {
        super::scene_marks::clear(self.hot_key());
        super::hot::apply(self.hot_key(), super::hot::HotChange::DropScenes);
        for (name, _) in super::relocate::assets(self.client(), self.place()).await?.into_iter().filter(|(n, _)| n.starts_with(super::scene_cache::SCENE_PREFIX)) {
            self.client().discard(self.place(), &name).await?;
        }
        super::scene_marks::settle(self.hot_key());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::records::{Chat, Fact, Record, Turn};
    use super::super::{hot, Memory};
    use super::{FORGOTTEN_REPLIED, FORGOTTEN_SAID, FORGOTTEN_TITLE};
    use crate::dkg::{node, DkgClient, Place};

    #[test]
    fn a_cleared_turn_keeps_its_place_and_loses_its_words() {
        let turn = Turn::new("Please remember my sister is Maya", "I'll remember Maya.", "claude", "2026-12-11T10:00:00Z", "c1").with_mode("assistant");
        let cleared = turn.forgotten();
        assert_eq!((cleared.id.as_str(), cleared.at.as_str(), cleared.chat.as_str(), cleared.mode.as_str()), (turn.id.as_str(), turn.at.as_str(), "c1", "assistant"));
        assert_eq!((cleared.said.as_str(), cleared.replied.as_str()), (FORGOTTEN_SAID, FORGOTTEN_REPLIED));
        assert_eq!(cleared.asset_name(), turn.asset_name(), "written again under the same name");
        assert_eq!(Turn::id_for(&turn.said, &turn.at), turn.id, "a fact can link the turn before it exists");
    }

    #[test]
    fn a_fact_links_the_turn_it_was_learned_in_only_when_known() {
        let words = |f: &Fact| f.quads().iter().map(|q| format!("{q:?}")).collect::<String>();
        let old = Fact::new("Your sister is Maya", "person", "2026-12-11T10:00:00Z");
        assert!(!words(&old).contains("learnedFrom"), "a fact with no turn links none");
        let taught = old.clone().taught_in("t1", "c1");
        assert!(words(&taught).contains("learnedFrom") && words(&taught).contains("turn:t1") && words(&taught).contains("chat:c1"));
        assert_eq!(taught.id, old.id, "the link never changes which fact it is");
    }

    #[test]
    fn a_turn_written_again_replaces_itself_in_the_mirror() {
        // Its own graph only: the mirror is shared with tests running at the same time.
        let g = "scrub-hot-test";
        let turn = Turn::new("Please remember my sister is Maya", "Noted.", "claude", "2026-12-11T10:00:00Z", "c1");
        hot::load(g, hot::Snapshot { facts: vec![], pinned: Default::default(), recent: vec![turn.clone()], practice: vec![], scene_keys: None, streak: 0 });
        hot::apply(g, hot::HotChange::Turn(turn.forgotten()));
        let recent = hot::get(g).unwrap().recent;
        assert_eq!(recent.len(), 1, "replaced, not added");
        assert_eq!(recent[0].said, FORGOTTEN_SAID);
    }

    /// The real node: forgetting a fact clears the turn that taught it (and renames the chat it
    /// named), touches no other turn, and a fact replaced by a newer one leaves its turn as it
    /// was. `cargo test --lib live_forgetting -- --ignored --nocapture` (writes only to
    /// `umoja-desk-scrubtest-*`, made-up words).
    #[tokio::test]
    #[ignore]
    async fn live_forgetting_a_fact_clears_the_turn_that_taught_it() {
        let loc = node::locate(&dirs::home_dir().unwrap().join(".dkg")).expect("a DKG node in ~/.dkg");
        let client = DkgClient::new(&loc);
        let graph = format!("umoja-desk-scrubtest-{}", chrono::Utc::now().timestamp_millis());
        client.ensure_graph(&graph, "scrub test").await.unwrap();
        client.ensure_sub_graph(&graph, "keeper-t").await.unwrap();
        let memory = Memory::at(client, Place::new(&graph, Some("keeper-t")));
        let (t1, t2, t3) = ("2026-12-11T10:00:00Z", "2026-12-11T10:01:00Z", "2026-12-11T10:02:00Z");
        let first = "Please remember my sister is Maya Comet";
        let chat = Chat::start(first, t1);
        memory.write(&chat).await;
        let taught = Turn::new(first, "I'll remember that your sister is Maya Comet.", "claude", t1, &chat.id);
        memory.write(&taught).await;
        memory.write(&Fact::new("Your sister is Maya Comet", "person", t1).taught_in(&taught.id, &chat.id)).await;
        let other = Turn::new("What's 17 times 23?", "391.", "instant", t2, &chat.id);
        memory.write(&other).await;
        let moved_from = Turn::new("Remember I live in Arima", "Noted, Arima.", "claude", t3, &chat.id);
        memory.write(&moved_from).await;
        memory.write(&Fact::new("You live in Arima", "place", t3).taught_in(&moved_from.id, &chat.id)).await;

        // A newer fact replaces the old address: no one asked to forget, so the turn stays.
        let replaced = memory.replace_stale(&Fact::new("You live in Boston", "place", t3)).await;
        assert_eq!(replaced.len(), 1, "the old address was replaced");
        let gone = memory.forget("Your sister is Maya Comet").await.unwrap();
        assert_eq!(gone.len(), 1);

        hot::clear();
        let turns = memory.chat_turns(&chat.id).await.unwrap();
        let by_id = |id: &str| turns.iter().find(|t| t.id == id).cloned().unwrap();
        println!("{:?}", turns.iter().map(|t| (&t.said, &t.replied)).collect::<Vec<_>>());
        assert_eq!(turns.len(), 3, "every turn keeps its place");
        assert_eq!((by_id(&taught.id).said.as_str(), by_id(&taught.id).replied.as_str()), (FORGOTTEN_SAID, FORGOTTEN_REPLIED), "the words that taught it are gone");
        assert_eq!(by_id(&other.id).said, other.said, "another turn is untouched");
        assert_eq!(by_id(&moved_from.id).said, moved_from.said, "a replaced fact's turn is untouched");
        assert!(!turns.iter().any(|t| t.said.contains("Maya") || t.replied.contains("Maya")), "Maya is nowhere in the chat");
        let chats = memory.chats().await.unwrap();
        assert_eq!(chats.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), [FORGOTTEN_TITLE], "the chat it named is renamed");
        assert!(memory.facts().await.unwrap().0.iter().all(|f| !f.text.contains("Maya")), "the fact is gone");
    }

    /// DESK-ERASE-003 on a real node: a forget made while the node can't be reached still stops
    /// the kept scenes being served, and the next read of the node erases them. Run with
    /// KEEPER_HOME set to a scratch folder (the mark file lives there).
    #[tokio::test]
    #[ignore]
    async fn live_a_forget_while_the_node_is_down_holds_and_is_finished_later() {
        use super::super::scene_cache::{key, CachedScene, SCENE_PREFIX};
        use super::super::scene_marks;
        assert!(std::env::var("KEEPER_HOME").is_ok(), "set KEEPER_HOME to a scratch folder");
        let loc = node::locate(&dirs::home_dir().unwrap().join(".dkg")).expect("a DKG node in ~/.dkg");
        let client = DkgClient::new(&loc);
        let graph = format!("umoja-desk-markdown-{}", chrono::Utc::now().timestamp_millis());
        client.ensure_graph(&graph, "scene mark test").await.unwrap();
        client.ensure_sub_graph(&graph, "keeper-t").await.unwrap();
        let place = Place::new(&graph, Some("keeper-t"));
        let memory = Memory::at(client, place.clone());
        let t1 = "2026-12-11T10:00:00Z";
        let fact = Fact::new("Your cousin is Zed Orbit", "person", t1);
        memory.write(&fact).await;
        let asked = "Explain rainbows";
        let panels: Vec<_> = serde_json::from_value::<crate::stage::Panel>(serde_json::json!({"kind": "text", "title": "t", "body": "b"})).ok().into_iter().collect();
        memory.write(&CachedScene { key: key(asked), question: asked.into(), reply: "Zed Orbit's rainbow.".into(), panels, at: t1.into() }).await;
        let scenes_on_node = |m: Memory| async move { super::super::relocate::assets(m.client(), m.place()).await.unwrap().into_iter().filter(|(n, _)| n.starts_with(SCENE_PREFIX)).count() };
        assert_eq!(scenes_on_node(memory.clone()).await, 1);

        // The node can't be reached: nothing listens on this port.
        let down = Memory::at(DkgClient::new(&node::NodeLocation { port: 9, ..loc.clone() }), place);
        down.forget_fact(&fact).await;
        assert!(scene_marks::pending(memory.hot_key()), "the erase is still owed");
        hot::clear();
        assert!(memory.cached_scene(asked).await.unwrap().is_none(), "never served, though the node still holds it");
        assert_eq!(scenes_on_node(memory.clone()).await, 1, "still on the node");

        // The next read of the node finishes the erase.
        hot::clear();
        memory.recall("hello", "c1", "assistant").await.unwrap();
        assert_eq!(scenes_on_node(memory.clone()).await, 0, "erased once the node answered");
        assert!(!scene_marks::pending(memory.hot_key()));

        // Again, finished by the health list's "Finish now" instead of a read (FIX-0089).
        let later = "2026-12-11T10:05:00Z";
        memory.write(&CachedScene { key: key("Explain tides"), question: "Explain tides".into(), reply: "The moon.".into(), panels: serde_json::from_value::<crate::stage::Panel>(serde_json::json!({"kind": "text", "title": "t", "body": "b"})).ok().into_iter().collect(), at: later.into() }).await;
        down.forget_fact(&fact).await;
        assert!(super::super::erase_owed(memory.hot_key()), "the health list sees it owed");
        assert!(down.finish_erase().await.is_err(), "with the node still unreachable, Finish now says it failed");
        assert!(super::super::erase_owed(memory.hot_key()), "and the erase stays owed");
        memory.finish_erase().await.expect("the node answers now");
        assert_eq!(scenes_on_node(memory.clone()).await, 0);
        assert!(!super::super::erase_owed(memory.hot_key()), "nothing owed after Finish now");
        down.finish_erase().await.expect("nothing owed: nothing to do, even offline");
    }

    /// DESK-ERASE-002 on a real node: forgetting a fact erases the scene cached under the question
    /// that taught it and every other kept scene (a lesson may quote any fact it was given).
    #[tokio::test]
    #[ignore]
    async fn live_forgetting_a_fact_erases_every_kept_scene() {
        use super::super::scene_cache::CachedScene;
        let loc = node::locate(&dirs::home_dir().unwrap().join(".dkg")).expect("a DKG node in ~/.dkg");
        let client = DkgClient::new(&loc);
        let graph = format!("umoja-desk-scenetest-{}", chrono::Utc::now().timestamp_millis());
        client.ensure_graph(&graph, "scene erase test").await.unwrap();
        client.ensure_sub_graph(&graph, "keeper-t").await.unwrap();
        let memory = Memory::at(client, Place::new(&graph, Some("keeper-t")));
        let t1 = "2026-12-11T10:00:00Z";
        let asked = "Explain who my cousin Zed Orbit is";
        let chat = Chat::start(asked, t1);
        memory.write(&chat).await;
        let taught = Turn::new(asked, "Zed Orbit is your cousin.", "claude", t1, &chat.id);
        memory.write(&taught).await;
        memory.write(&Fact::new("Your cousin is Zed Orbit", "person", t1).taught_in(&taught.id, &chat.id)).await;
        let panel = || serde_json::from_value::<crate::stage::Panel>(serde_json::json!({"kind": "text", "title": "t", "body": "b"})).ok();
        let panels: Vec<_> = panel().into_iter().collect();
        let kept = CachedScene { key: super::super::scene_cache::key(asked), question: asked.into(), reply: "Zed Orbit is your cousin.".into(), panels: panels.clone(), at: t1.into() };
        let other_q = "Explain rainbows";
        let other = CachedScene { key: super::super::scene_cache::key(other_q), question: other_q.into(), reply: "Light bends.".into(), panels, at: t1.into() };
        memory.write(&kept).await;
        memory.write(&other).await;
        hot::clear();
        assert!(memory.cached_scene(asked).await.unwrap().is_some(), "the scene was kept before");

        let gone = memory.forget("Your cousin is Zed Orbit").await.unwrap();
        assert_eq!(gone.len(), 1);
        assert!(memory.cached_scene(asked).await.unwrap().is_none(), "hot memory forgot it at once");
        hot::clear();
        assert!(memory.cached_scene(asked).await.unwrap().is_none(), "and it is gone from the node");
        assert!(memory.cached_scene(other_q).await.unwrap().is_none(), "every kept lesson goes: any may quote the fact");
    }
}
