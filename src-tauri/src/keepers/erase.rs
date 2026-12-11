//! Erasing everything a keeper remembers from the memory node (FIX-0072), shared by removing a
//! keeper and by erasing its memory while keeping it.

use super::{legacy_place_of, place_of};
use crate::kernel::settings::KeeperProfile;
use crate::kernel::{DeskError, Result};
use crate::state::AppState;

/// Whether two keepers keep their memory (or its old backup) in the same place.
pub(super) fn shares_memory(a: &KeeperProfile, b: &KeeperProfile) -> bool {
    let places = |k: &KeeperProfile| std::iter::once(place_of(k)).chain(legacy_place_of(k)).collect::<Vec<_>>();
    let theirs = places(b);
    places(a).iter().any(|p| theirs.contains(p))
}

/// Erase all of `keeper`'s memory, or say why not (the keeper is then kept).
pub(super) async fn erase_memory(state: &AppState, keeper: &KeeperProfile) -> Result<()> {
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
