//! No silent failures (LES-014): a write the node could not take right now waits here
//! (`outbox.jsonl`, 0600, this computer only) and is sent again on the next successful write.

use serde::{Deserialize, Serialize};

use crate::dkg::{DkgClient, Quad};
use crate::kernel::paths;

#[derive(Serialize, Deserialize)]
struct Pending {
    graph: String,
    /// The sub-graph (missing in lines written before sub-graphs: the graph itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sub: Option<String>,
    name: String,
    quads: Vec<PendingQuad>,
}

#[derive(Serialize, Deserialize)]
struct PendingQuad {
    subject: String,
    predicate: String,
    object: String,
}

pub fn hold(place: &crate::dkg::Place, name: &str, quads: &[Quad]) {
    let pending = Pending {
        graph: place.graph.clone(),
        sub: place.sub.clone(),
        name: name.into(),
        quads: quads.iter().map(|q| PendingQuad { subject: q.subject.clone(), predicate: q.predicate.clone(), object: q.object.clone() }).collect(),
    };
    let Ok(line) = serde_json::to_string(&pending) else { return };
    let path = paths::outbox_file();
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    text.push_str(&line);
    text.push('\n');
    let _ = paths::write_private(&path, text.as_bytes());
}

/// Drop every waiting write for `place` (its memory is being erased: a write sent later would
/// bring words back). Returns how many were dropped.
pub fn drop_place(place: &crate::dkg::Place) -> usize {
    let path = paths::outbox_file();
    let Ok(text) = std::fs::read_to_string(&path) else { return 0 };
    let (gone, kept) = without_place(&text, place);
    if gone > 0 {
        let _ = paths::write_private(&path, kept.as_bytes());
    }
    gone
}

/// The outbox text without `place`'s lines (unreadable lines are kept, as `flush` keeps them).
fn without_place(text: &str, place: &crate::dkg::Place) -> (usize, String) {
    let mut kept = String::new();
    let mut gone = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        match serde_json::from_str::<Pending>(line) {
            Ok(p) if p.graph == place.graph && p.sub == place.sub => gone += 1,
            _ => {
                kept.push_str(line);
                kept.push('\n');
            }
        }
    }
    (gone, kept)
}

pub fn waiting() -> usize {
    std::fs::read_to_string(paths::outbox_file()).map(|t| t.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0)
}

/// Send what is waiting; what fails again stays.
pub async fn flush(client: &DkgClient) {
    let path = paths::outbox_file();
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let mut kept = String::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(p) = serde_json::from_str::<Pending>(line) else { continue };
        let quads: Vec<Quad> = p.quads.iter().map(|q| Quad { subject: q.subject.clone(), predicate: q.predicate.clone(), object: q.object.clone() }).collect();
        // Kept already (a 409) counts as sent: retrying it forever would never succeed.
        if let Err(e) = client.write_asset(crate::dkg::Place::new(&p.graph, p.sub.as_deref()), &p.name, &quads).await {
            if matches!(e, crate::kernel::DeskError::Exists(_)) {
                continue;
            }
            kept.push_str(line);
            kept.push('\n');
        }
    }
    let _ = paths::write_private(&path, kept.as_bytes());
}

#[cfg(test)]
mod tests {
    use crate::dkg::Place;

    #[test]
    fn erasing_a_place_drops_only_its_waiting_writes() {
        let line = |graph: &str, sub: Option<&str>, name: &str| serde_json::to_string(&super::Pending { graph: graph.into(), sub: sub.map(String::from), name: name.into(), quads: vec![] }).unwrap();
        let text = [line("home", Some("keeper-a"), "desk-fact-1"), line("home", Some("keeper-b"), "desk-fact-2"), line("home", None, "desk-fact-3"), "not json".into(), line("home", Some("keeper-a"), "desk-turn-1")].join("\n");
        let (gone, kept) = super::without_place(&text, &Place::new("home", Some("keeper-a")));
        assert_eq!(gone, 2);
        assert!(kept.contains("desk-fact-2") && kept.contains("desk-fact-3") && kept.contains("not json"));
        assert!(!kept.contains("desk-fact-1") && !kept.contains("desk-turn-1"));
        let (gone, _) = super::without_place(&text, &Place::new("home", None));
        assert_eq!(gone, 1, "the whole graph is not its sub-graphs");
    }
}
