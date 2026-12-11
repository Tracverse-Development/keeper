//! Removing a keeper from this computer, and with it (by default) everything it remembers
//! (FIX-0072): the memory is erased first and the keeper is kept, with the reason, when that
//! cannot be done completely.

use tauri::State;

use super::{kit, legacy_place_of, list, place_of, KeeperList};
use crate::kernel::settings::KeeperProfile;
use crate::kernel::{DeskError, Result};
use crate::state::AppState;

/// Remove a keeper from this computer. With `erase`, everything it remembers is erased from the
/// memory node first (`Memory::erase_all`), and the keeper is kept, with the reason, when that
/// cannot be done completely: removing never leaves half its memory behind unseen. Without
/// `erase` its memory stays on the node (as before 0.25), reachable by restoring a backup.
#[tauri::command]
pub async fn keepers_remove(state: State<'_, AppState>, id: String, erase: bool) -> Result<KeeperList> {
    let settings = state.settings();
    if settings.keepers.len() <= 1 {
        return Err(DeskError::Invalid("Keep at least one keeper.".into()));
    }
    if erase {
        let keeper = settings.keepers.iter().find(|k| k.id == id).cloned().ok_or_else(|| DeskError::Invalid("That keeper isn't on this computer.".into()))?;
        if let Some(other) = settings.keepers.iter().find(|k| k.id != id && shares_memory(k, &keeper)) {
            return Err(DeskError::Invalid(format!("{} keeps its memory in the same place as {}, so I can't erase it alone. Remove it without erasing.", keeper.name, other.name)));
        }
        erase_memory(&state, &keeper).await?;
    }
    // Its reminders scheduled this session leave with it: none goes off later (FIX-0074).
    state.reminders.forget_keeper(&id);
    // Its personal pictures are personal data: they go with it.
    for (kind, _) in kit::personal::KINDS {
        kit::personal::remove(&id, kind)?;
    }
    state.update_settings(|s| {
        s.keepers.retain(|k| k.id != id);
        if s.active_keeper == id {
            s.active_keeper = s.keepers.first().map(|k| k.id.clone()).unwrap_or_default();
        }
    })?;
    state.refresh_voice_names();
    Ok(list(&state))
}

/// Whether two keepers keep their memory (or its old backup) in the same place.
fn shares_memory(a: &KeeperProfile, b: &KeeperProfile) -> bool {
    let places = |k: &KeeperProfile| std::iter::once(place_of(k)).chain(legacy_place_of(k)).collect::<Vec<_>>();
    let theirs = places(b);
    places(a).iter().any(|p| theirs.contains(p))
}

/// Erase all of `keeper`'s memory, or say why not (the keeper is then kept).
async fn erase_memory(state: &AppState, keeper: &KeeperProfile) -> Result<()> {
    let couldnt = |why: &str| DeskError::Invalid(format!("I couldn't erase {}'s memory {why}, so I haven't removed {}. Try again in a moment.", keeper.name, keeper.name));
    let memory = state.memory_for(keeper).map_err(|_| couldnt("(the memory node isn't running)"))?;
    let report = memory.erase_all().await.map_err(|_| couldnt("(the memory node didn't answer)"))?;
    if report.left > 0 {
        return Err(couldnt(&format!("completely ({} records are still there)", report.left)));
    }
    Ok(())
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
}
