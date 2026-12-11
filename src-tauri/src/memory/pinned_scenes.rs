//! Pinned scenes: a Stage scene the person wants on hand in every chat (a times table, a
//! packing checklist). One `desk:PinnedScene` asset per pin (its panels as JSON) and one
//! `desk:SceneUnpinned` per unpin; the list is pins minus unpins, worked out in Rust because
//! Working Memory cannot join across assets (LES-001). The window's commands (`scenes_pinned`,
//! `scene_pin`, `scene_unpin`) are in `commands::memory`; they resolve the keeper and call here.

use serde::Serialize;

use crate::dkg::ontology::{entity, pred, ASSISTANT};
use crate::dkg::{AssetBuilder, Layer, Quad};
use crate::kernel::slug::short_hash;
use crate::kernel::{time, DeskError, Result};
use crate::stage::Panel;

use super::records::Record;
use super::Memory;

const PREFIXES: &str = "PREFIX desk: <https://umojaark.com/ns/desk#> PREFIX schema: <http://schema.org/> PREFIX prov: <http://www.w3.org/ns/prov#> ";
const MOST_PINS: usize = 30;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedScene {
    pub id: String,
    pub title: String,
    pub panels: Vec<Panel>,
    pub at: String,
}

impl Record for PinnedScene {
    fn asset_name(&self) -> String {
        format!("desk-pinscene-{}-{}", self.id, short_hash(&self.at, 10))
    }
    fn quads(&self) -> Vec<Quad> {
        AssetBuilder::new(&entity("pinscene", &self.id))
            .a("desk:PinnedScene")
            .text("desk:pinId", &self.id)
            .text(pred::NAME, &self.title)
            .text(pred::PANELS, &serde_json::to_string(&self.panels).unwrap_or_default())
            .link(pred::BY, ASSISTANT)
            .time(pred::AT, &self.at)
            .build()
    }
}

struct Unpinned {
    id: String,
    at: String,
}

impl Record for Unpinned {
    fn asset_name(&self) -> String {
        format!("desk-unpin-{}-{}", self.id, short_hash(&self.at, 10))
    }
    fn quads(&self) -> Vec<Quad> {
        AssetBuilder::new(&entity("unpin", &short_hash(&format!("{}{}", self.id, self.at), 16)))
            .a("desk:SceneUnpinned")
            .text("desk:pinId", &self.id)
            .time(pred::AT, &self.at)
            .build()
    }
}

/// The same scene pinned twice is one pin.
pub fn pin_id(title: &str, panels: &[Panel]) -> String {
    short_hash(&format!("{title}\u{0}{}", serde_json::to_string(panels).unwrap_or_default()), 16)
}

impl Memory {
    /// Pins newest first: the latest pin or unpin of each id decides.
    pub async fn pinned_scenes(&self) -> Result<Vec<PinnedScene>> {
        let pins = format!("{PREFIXES}SELECT ?id ?title ?panels ?at WHERE {{ ?s a desk:PinnedScene ; desk:pinId ?id ; schema:name ?title ; desk:panels ?panels ; prov:generatedAtTime ?at }} ORDER BY DESC(?at) LIMIT 200");
        let unpins = format!("{PREFIXES}SELECT ?id ?at WHERE {{ ?s a desk:SceneUnpinned ; desk:pinId ?id ; prov:generatedAtTime ?at }} ORDER BY DESC(?at) LIMIT 400");
        let (pins, unpins) = (self.client().query(self.place(), &pins, Layer::Working).await?, self.client().query(self.place(), &unpins, Layer::Working).await?);
        let last_unpin = |id: &str| unpins.iter().filter(|u| u.get("id").map(String::as_str) == Some(id)).filter_map(|u| u.get("at").cloned()).max();
        let mut out: Vec<PinnedScene> = Vec::new();
        for row in pins {
            let (Some(id), Some(at)) = (row.get("id"), row.get("at")) else { continue };
            if out.iter().any(|p| &p.id == id) || last_unpin(id).is_some_and(|u| &u >= at) {
                continue;
            }
            let panels = serde_json::from_str::<serde_json::Value>(row.get("panels").map(String::as_str).unwrap_or("[]")).map(|v| crate::stage::read(&v)).unwrap_or_default();
            if !panels.is_empty() {
                out.push(PinnedScene { id: id.clone(), title: row.get("title").cloned().unwrap_or_default(), panels, at: at.clone() });
            }
            if out.len() == MOST_PINS {
                break;
            }
        }
        Ok(out)
    }

    /// Take a scene off the pinned list (the pin itself stays in the graph's history).
    pub async fn unpin_scene(&self, id: &str) {
        self.write(&Unpinned { id: id.to_string(), at: time::now_iso() }).await;
    }
}

/// Pin a scene (its panels are re-read and capped like any engine output).
pub async fn pin(memory: &Memory, title: &str, panels: &serde_json::Value) -> Result<PinnedScene> {
    let panels = crate::stage::read(panels);
    if panels.is_empty() {
        return Err(DeskError::Invalid("There's nothing on this scene to pin.".into()));
    }
    let title: String = title.trim().chars().take(80).collect();
    let pin = PinnedScene { id: pin_id(&title, &panels), title, panels, at: time::now_iso() };
    memory.write(&pin).await;
    Ok(pin)
}

/// Unpin a scene by its id (16 hex digits; anything else is refused).
pub async fn unpin(memory: &Memory, id: &str) -> Result<()> {
    if id.len() != 16 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(DeskError::Invalid("That isn't a pinned scene.".into()));
    }
    memory.unpin_scene(id).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::dkg::node::NodeLocation;
    use crate::dkg::{DkgClient, Place};
    use crate::memory::Memory;

    /// A keeper's memory on a node that is not there (port 9: nothing listens), so a test proves
    /// its check refuses before anything is written.
    fn nowhere() -> Memory {
        let loc = NodeLocation { home: Default::default(), port: 9, token: String::new() };
        Memory::at(DkgClient::new(&loc), Place::new("g", Some("keeper-t")))
    }

    // DESK-ARCH-001: the checks moved out of the window commands with the work; they still refuse.
    #[tokio::test]
    async fn an_empty_scene_or_a_wrong_id_is_refused() {
        let memory = nowhere();
        let empty = super::pin(&memory, "Times table", &serde_json::json!([])).await.unwrap_err();
        assert!(empty.to_string().contains("nothing on this scene"), "{empty}");
        for id in ["", "zzzzzzzzzzzzzzzz", "0123456789abcdef0", "../../etc/passwd"] {
            assert!(super::unpin(&memory, id).await.is_err(), "{id:?} must be refused");
        }
        let bad_chat = crate::memory::chats::change(&memory, "not a chat id", Some("x"), None).await.unwrap_err();
        assert!(bad_chat.to_string().contains("chat id"), "{bad_chat}");
    }
}
