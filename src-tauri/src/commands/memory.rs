//! The window's commands over a keeper's chats and pinned scenes. They live in the composition
//! root because they need the app's state to find the keeper's memory; the work itself is in
//! `memory::chats` and `memory::pinned_scenes`, which never see the app's state (DESK-ARCH-001).

use tauri::State;

use crate::kernel::Result;
use crate::memory::chats::{self, Found};
use crate::memory::pinned_scenes::{self, PinnedScene};
use crate::memory::Chat;
use crate::memory::Memory;
use crate::state::AppState;

/// The named keeper's memory, or the active keeper's when none is named.
fn memory(state: &AppState, keeper: Option<String>) -> Result<Memory> {
    state.memory_for(&state.keeper_or_active(keeper.as_deref().unwrap_or(""))?)
}

/// Rename and/or pin a chat (a field left out is unchanged).
#[tauri::command]
pub async fn chat_change(state: State<'_, AppState>, keeper: Option<String>, chat: String, title: Option<String>, pinned: Option<bool>) -> Result<Chat> {
    chats::change(&memory(&state, keeper)?, &chat, title.as_deref(), pinned).await
}

/// Search a keeper's conversations.
#[tauri::command]
pub async fn chats_search(state: State<'_, AppState>, keeper: Option<String>, query: String) -> Result<Vec<Found>> {
    chats::search(&memory(&state, keeper)?, &query).await
}

/// The scenes pinned in every chat.
#[tauri::command]
pub async fn scenes_pinned(state: State<'_, AppState>, keeper: Option<String>) -> Result<Vec<PinnedScene>> {
    memory(&state, keeper)?.pinned_scenes().await
}

/// Pin a scene.
#[tauri::command]
pub async fn scene_pin(state: State<'_, AppState>, keeper: Option<String>, title: String, panels: serde_json::Value) -> Result<PinnedScene> {
    pinned_scenes::pin(&memory(&state, keeper)?, &title, &panels).await
}

/// Take a scene off the pinned list.
#[tauri::command]
pub async fn scene_unpin(state: State<'_, AppState>, keeper: Option<String>, id: String) -> Result<()> {
    pinned_scenes::unpin(&memory(&state, keeper)?, &id).await
}
