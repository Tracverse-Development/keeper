//! Erasing everything a keeper remembers from the memory node (FIX-0072), shared by removing a
//! keeper and by erasing its memory while keeping it (`keepers_erase_memory`).

use tauri::State;

use super::{legacy_place_of, place_of, write_profile};
use crate::memory::EraseReport;
use crate::kernel::settings::KeeperProfile;
use crate::kernel::{DeskError, Result};
use crate::state::AppState;

/// Whether two keepers keep their memory (or its old backup) in the same place.
pub(super) fn shares_memory(a: &KeeperProfile, b: &KeeperProfile) -> bool {
    let places = |k: &KeeperProfile| std::iter::once(place_of(k)).chain(legacy_place_of(k)).collect::<Vec<_>>();
    let theirs = places(b);
    places(a).iter().any(|p| theirs.contains(p))
}

/// Erase all of `keeper`'s memory, or say why not. `kept` ends the sentence with what was left
/// as it was ("so I haven't removed Pip").
pub(super) async fn erase_memory(state: &AppState, keeper: &KeeperProfile, kept: &str) -> Result<EraseReport> {
    let couldnt = |why: &str| DeskError::Invalid(format!("I couldn't erase {}'s memory {why}, {kept}. Try again in a moment.", keeper.name));
    let memory = state.memory_for(keeper).map_err(|_| couldnt("(the memory node isn't running)"))?;
    let report = memory.erase_all().await.map_err(|_| couldnt("(the memory node didn't answer)"))?;
    if report.left > 0 {
        return Err(couldnt(&format!("completely ({} records are still there)", report.left)));
    }
    Ok(report)
}

/// Erase everything keeper `id` remembers (facts, chats, reminders, routines, what it learned)
/// and keep the keeper: its name, body, soul and outfit stay, and it starts again with an empty
/// memory. Its reminders stop at once (FIX-0074), the erase is checked to have left nothing, and
/// its profile and soul are written back into its place so it is still itself. Never a place
/// another keeper uses.
#[tauri::command]
pub async fn keepers_erase_memory(state: State<'_, AppState>, id: String) -> Result<EraseReport> {
    let settings = state.settings();
    let keeper = settings.keepers.iter().find(|k| k.id == id).cloned().ok_or_else(|| DeskError::Invalid("That keeper isn't on this computer.".into()))?;
    if let Some(other) = settings.keepers.iter().find(|k| k.id != id && shares_memory(k, &keeper)) {
        return Err(DeskError::Invalid(format!("{} keeps its memory in the same place as {}, so I can't erase it alone.", keeper.name, other.name)));
    }
    // Before the erase: a repeating reminder going off meanwhile must not write itself back.
    state.reminders.forget_keeper(&id);
    let report = erase_memory(&state, &keeper, "so some of it may still be there").await?;
    let client = state.client()?;
    write_profile(&client, &keeper, &state.soul(&keeper.soul)).await?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keepers_that_share_a_memory_place_are_never_erased_alone() {
        let keeper = |id: &str, graph: &str, sub: Option<&str>, legacy: Option<&str>| crate::kernel::settings::KeeperProfile { id: id.into(), graph_id: graph.into(), memory_sub: sub.map(String::from), legacy_graph: legacy.map(String::from), ..Default::default() };
        let a = keeper("a", "home", Some("keeper-a"), Some("keeper-old-a"));
        let b = keeper("b", "home", Some("keeper-b"), None);
        assert!(!super::shares_memory(&a, &b), "two sub-graphs of one home graph are separate");
        assert!(super::shares_memory(&a, &keeper("c", "home", Some("keeper-a"), None)));
        assert!(super::shares_memory(&a, &keeper("d", "keeper-old-a", None, None)), "its old backup is another keeper's graph");
    }

    /// The real node: a keeper whose memory is erased and kept still has its profile and soul,
    /// recalls nothing it was told, and remembers again afterwards; another keeper is untouched.
    /// `cargo test --lib live_erase_and_keep -- --ignored --nocapture` (writes only to
    /// `umoja-desk-erasekeep-*`, made-up words).
    #[tokio::test]
    #[ignore]
    async fn live_erase_and_keep_leaves_the_keeper_itself_with_an_empty_memory() {
        use crate::dkg::{node, DkgClient, Place};
        use crate::memory::{Fact, Memory};
        let loc = node::locate(&dirs::home_dir().unwrap().join(".dkg")).expect("a DKG node in ~/.dkg");
        let client = DkgClient::new(&loc);
        let graph = format!("umoja-desk-erasekeep-{}", chrono::Utc::now().timestamp_millis());
        let keeper = |id: &str, name: &str| crate::kernel::settings::KeeperProfile { id: id.into(), name: name.into(), role: "assistant".into(), skin: "dog".into(), graph_id: graph.clone(), memory_sub: Some(format!("keeper-{id}")), ..Default::default() };
        let (pip, nova) = (keeper("pip", "Pip"), keeper("nova", "Nova"));
        let soul = crate::keepers::kit::souls::builtin().remove(0);
        for k in [&pip, &nova] {
            super::write_profile(&client, k, &soul).await.unwrap();
        }
        let at = "2026-12-11T10:00:00Z";
        let (a, b) = (Memory::at(client.clone(), Place::new(&graph, pip.memory_sub.as_deref())), Memory::at(client.clone(), Place::new(&graph, nova.memory_sub.as_deref())));
        a.write(&Fact::new("Your favourite fruit is the starfruit", "general", at)).await;
        b.write(&Fact::new("Your cat is Pepper", "general", at)).await;

        let report = a.erase_all().await.unwrap();
        let (_, verified) = super::write_profile(&client, &pip, &soul).await.unwrap();
        println!("{report:?}");
        assert_eq!(report.left, 0);
        assert!(verified, "the profile is back and reads as Pip");
        crate::memory::hot::clear();
        assert!(a.facts().await.unwrap().0.is_empty(), "Pip recalls nothing it was told");
        a.write(&Fact::new("Your favourite colour is teal", "general", at)).await;
        crate::memory::hot::clear();
        let again: Vec<String> = a.facts().await.unwrap().0.into_iter().map(|f| f.text).collect();
        assert_eq!(again, vec!["Your favourite colour is teal".to_string()], "Pip remembers again");
        let kept: Vec<String> = b.facts().await.unwrap().0.into_iter().map(|f| f.text).collect();
        assert_eq!(kept, vec!["Your cat is Pepper".to_string()], "Nova is untouched");
    }
}
