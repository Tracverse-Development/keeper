//! The window's connector commands (Settings, Connections): what the person's Claude account has
//! connected and which of those Keeper can use, and switching one on or off. Registered in
//! `lib.rs` as `connectors::commands::connectors_status` and `connectors_set`.

use serde::Serialize;
use tauri::State;

use super::status::{self, Login, Server};
use super::CATALOGUE;
use crate::kernel::settings::Settings;
use crate::kernel::{DeskError, Result};
use crate::state::AppState;

/// Where the person connects services to their Claude account.
const CONNECT_AT: &str = "https://claude.ai/customize/connectors";

/// One service as Settings shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceRow {
    /// claude.ai's name for it.
    pub name: String,
    /// "connected", "needs-sign-in" or "failed" (on the Claude account); "not-connected" for a
    /// service Keeper can use that the account hasn't connected yet.
    pub state: &'static str,
    /// Keeper's id when Keeper can use it (`connectors_set` takes it); None = not yet in Keeper.
    pub id: Option<&'static str>,
    pub what: Option<&'static str>,
    /// The modes that use it, by id.
    pub modes: Vec<&'static str>,
    pub on: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorsView {
    pub login: Login,
    pub services: Vec<ServiceRow>,
    pub connect_at: &'static str,
}

/// Check the person's Claude Code now and describe every service for Settings: the ones Keeper
/// can use first (connected or not), then the rest of what the account has.
#[tauri::command]
pub async fn connectors_status(state: State<'_, AppState>) -> Result<ConnectorsView> {
    let (login, servers) = status::check().await;
    Ok(ConnectorsView { login, services: rows(&servers, &state.settings().connectors), connect_at: CONNECT_AT })
}

/// Switch the connector `id` on or off. Only catalogue ids are accepted.
#[tauri::command]
pub fn connectors_set(state: State<'_, AppState>, id: String, on: bool) -> Result<Settings> {
    if !CATALOGUE.iter().any(|c| c.id == id) {
        return Err(DeskError::Invalid("Keeper doesn't know that service.".into()));
    }
    state.update_settings(|s| {
        s.connectors.retain(|x| x != &id);
        if on {
            s.connectors.push(id.clone());
        }
    })
}

/// The rows Settings shows, from what `claude mcp list` found and what is switched on.
pub fn rows(servers: &[Server], switched_on: &[String]) -> Vec<ServiceRow> {
    let connected = |name: &str| servers.iter().find(|s| s.from_claude_ai && s.name == name).map(|s| s.state);
    // A service listed under two names (Gmail) is one row, under the name it is used by.
    let mut rows: Vec<ServiceRow> = CATALOGUE
        .iter()
        .map(|c| {
            let name = super::name_among(c, servers);
            ServiceRow { state: connected(&name).unwrap_or("not-connected"), name, id: Some(c.id), what: Some(c.what), modes: c.modes.to_vec(), on: switched_on.iter().any(|x| x == c.id) }
        })
        .collect();
    let in_catalogue = |name: &str| CATALOGUE.iter().any(|c| c.service == name || c.aliases.contains(&name));
    rows.extend(
        servers
            .iter()
            .filter(|s| s.from_claude_ai && !in_catalogue(&s.name))
            .map(|s| ServiceRow { name: s.name.clone(), state: s.state, id: None, what: None, modes: vec![], on: false }),
    );
    rows
}
