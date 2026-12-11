//! Removing a keeper from this computer, and with it (by default) everything it remembers
//! (FIX-0072): the memory is erased first and the keeper is kept, with the reason, when that
//! cannot be done completely.

use tauri::State;

use super::erase::{erase_memory, shares_memory};
use super::{kit, list, KeeperList};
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
        erase_memory(&state, &keeper, &format!("so I haven't removed {}", keeper.name)).await?;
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
