use super::Live;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use vibenote_core::ink::svg::{line, unline};
use vibenote_core::model::Stroke;
use vibenote_core::page::Strokes;
use vibesync::loro::VersionVector;
use vibesync::{Doc, Result};
use vibesync_folder::ink;

pub struct Pad {
    pub src: String,
    pub doc: Doc,
    seen: Option<VersionVector>,
    rows: HashMap<String, (String, Arc<Stroke>)>,
    order: Vec<String>,
}

pub fn is_ink(doc: &Doc) -> bool {
    let kind = doc.loro().get_map("base").get("kind").and_then(|kind| kind.into_value().ok()?.into_string().ok());
    kind.is_some_and(|kind| kind.as_str() == "Ink")
}

impl Pad {
    pub fn new(src: &str, doc: Doc) -> Self {
        Self { src: src.into(), doc, seen: None, rows: HashMap::new(), order: Vec::new() }
    }

    fn renew(&mut self) -> bool {
        let now = self.doc.loro().oplog_vv();
        if self.seen.as_ref() == Some(&now) {
            return false;
        }
        self.seen = Some(now);
        let mut old = std::mem::take(&mut self.rows);
        self.order.clear();
        for (id, text) in ink::strokes(&self.doc) {
            let known = old.remove(&id).filter(|(own, _)| *own == text);
            let Some(row) = known.or_else(|| unline(&text).map(|stroke| (text, Arc::new(stroke)))) else { continue };
            self.order.push(id.clone());
            self.rows.insert(id, row);
        }
        true
    }

    fn put(&mut self, stroke: &Arc<Stroke>) -> Result<()> {
        let text = line(stroke);
        ink::put(&self.doc, &stroke.id, &text)?;
        if self.rows.insert(stroke.id.clone(), (text, stroke.clone())).is_none() {
            self.order.push(stroke.id.clone());
        }
        Ok(())
    }
}

impl Live {
    pub(super) fn renew(&mut self) -> bool {
        self.pads.iter_mut().fold(false, |changed, pad| pad.renew() | changed)
    }

    pub(super) fn drawn(&self) -> Strokes {
        let mut seen = HashSet::new();
        let rows = self.pads.iter().flat_map(|pad| pad.order.iter().filter_map(|id| pad.rows.get(id)));
        Arc::new(rows.filter(|(_, stroke)| seen.insert(stroke.id.clone())).map(|(_, stroke)| stroke.clone()).collect())
    }

    pub(super) fn draw(&mut self, strokes: &Strokes) -> Result<()> {
        let own: HashMap<&str, &Arc<Stroke>> = strokes.iter().map(|stroke| (stroke.id.as_str(), stroke)).collect();
        for pad in &mut self.pads {
            let gone: Vec<String> = pad.order.iter().filter(|id| !own.contains_key(id.as_str())).cloned().collect();
            for id in gone {
                ink::cut(&pad.doc, &id)?;
                pad.rows.remove(&id);
            }
            pad.order.retain(|id| own.contains_key(id.as_str()));
            for id in pad.order.clone() {
                let new = own[id.as_str()];
                if pad.rows.get(&id).is_none_or(|(_, old)| !Arc::ptr_eq(old, new) && old != new) {
                    pad.put(new)?;
                }
            }
        }
        let known: HashSet<String> = self.pads.iter().flat_map(|pad| pad.order.iter().cloned()).collect();
        if let Some(first) = self.pads.first_mut() {
            strokes.iter().filter(|stroke| !known.contains(&stroke.id)).try_for_each(|stroke| first.put(stroke))?;
        }
        Ok(())
    }
}
