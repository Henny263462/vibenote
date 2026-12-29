mod adopt;
mod history;
mod keep;

pub use history::Version;

use crate::files;
use crate::model::{INK, Ink, Item, Kind, LAYOUT, Layout, Stroke};
use crate::vault::{Form, Vault, title};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const DOC_WIDTH: f32 = 720.;
pub const TEXT_WIDTH: f32 = 480.;

#[derive(Clone, Debug)]
pub struct Page {
    pub path: String,
    pub form: Form,
    pub layout: Layout,
    pub texts: BTreeMap<String, Arc<str>>,
    pub strokes: Arc<Vec<Arc<Stroke>>>,
    pub(crate) disk: Disk,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Disk {
    pub texts: BTreeMap<String, Arc<str>>,
    pub strokes: Arc<Vec<Arc<Stroke>>>,
    pub inks: Vec<String>,
    pub ink: Ink,
    pub layout: Option<Layout>,
    pub assets: BTreeSet<String>,
}

impl Page {
    pub fn load(vault: &Vault, path: &str) -> Result<Self> {
        let place = vault.at(path);
        if place.is_file() {
            return Self::doc(path, files::read_text(&place)?);
        }
        let mut layout: Layout = files::read_json(&place.join(LAYOUT))?;
        let saved = layout.clone();
        layout.title = title(path).into();
        adopt::adopt(&place, &mut layout.items);
        let (mut texts, mut inks, mut assets) = (BTreeMap::new(), Vec::new(), BTreeSet::new());
        let (mut ink, mut strokes, mut seen) = (Ink::default(), Vec::new(), BTreeSet::new());
        for item in &layout.items {
            let file = vault.at(&format!("{path}/{}", item.src));
            match item.kind {
                Kind::Text => {
                    if let Ok(text) = files::read_text(&file) {
                        texts.insert(item.src.clone(), text.into());
                    }
                }
                Kind::Ink => {
                    let Ok(mut found) = files::read_json::<Ink>(&file) else { continue };
                    let fresh = found.strokes.drain(..).filter(|stroke| stroke.id.is_empty() || seen.insert(stroke.id.clone()));
                    strokes.extend(fresh.map(Arc::new));
                    if inks.is_empty() {
                        ink = found;
                    }
                    inks.push(item.src.clone());
                }
                _ => {
                    assets.insert(item.src.clone());
                }
            }
        }
        let strokes = Arc::new(strokes);
        let disk = Disk { texts: texts.clone(), strokes: strokes.clone(), inks, ink, layout: Some(saved), assets };
        Ok(Self { path: path.into(), form: Form::Board, layout, texts, strokes, disk })
    }

    fn doc(path: &str, text: String) -> Result<Self> {
        let item = Item { id: "doc".into(), kind: Kind::Text, src: String::new(), w: Some(DOC_WIDTH), ..Item::default() };
        let layout = Layout { id: String::new(), title: title(path).into(), items: vec![item], ..Layout::default() };
        let texts = BTreeMap::from([(String::new(), Arc::from(text))]);
        let disk = Disk { texts: texts.clone(), ..Disk::default() };
        Ok(Self { path: path.into(), form: Form::Doc, layout, texts, strokes: Arc::default(), disk })
    }

    pub fn text(&self, item: &Item) -> Option<&Arc<str>> {
        self.texts.get(&item.src)
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.layout.items.iter().find(|item| item.id == id)
    }

    pub fn item_mut(&mut self, id: &str) -> Option<&mut Item> {
        self.layout.items.iter_mut().find(|item| item.id == id)
    }

    pub fn add_text(&mut self, text: &str, x: f32, y: f32) -> String {
        let name = crate::ids::fresh().to_lowercase();
        let mut item = Item::new(Kind::Text, format!("neu-{}.md", &name[name.len() - 6..]), x, y);
        item.w = Some(TEXT_WIDTH);
        item.z = self.top() + 1;
        self.texts.insert(item.src.clone(), text.into());
        let id = item.id.clone();
        self.layout.items.push(item);
        id
    }

    pub fn top(&self) -> i64 {
        self.layout.items.iter().map(|item| item.z).max().unwrap_or(0)
    }

    pub fn remove(&mut self, id: &str) {
        self.layout.items.retain(|item| item.id != id || item.locked);
    }

    pub fn is_changed(&self) -> bool {
        self.live_texts() != self.disk.texts
            || !Arc::ptr_eq(&self.strokes, &self.disk.strokes) && self.strokes != self.disk.strokes
            || self.form == Form::Board
                && self.disk.layout.as_ref().is_none_or(|old| old.items != self.layout.items || old.background != self.layout.background)
    }

    fn live_texts(&self) -> BTreeMap<String, Arc<str>> {
        let used = |src: &String| self.layout.items.iter().any(|item| item.kind == Kind::Text && item.src == *src);
        self.texts.iter().filter(|(src, _)| used(src)).map(|(src, text)| (src.clone(), text.clone())).collect()
    }

    pub fn plain(&self) -> String {
        let mut items: Vec<&Item> = self.layout.items.iter().filter(|item| item.kind == Kind::Text).collect();
        items.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        items.iter().filter_map(|item| self.text(item)).map(|text| text.trim_end()).collect::<Vec<_>>().join("\n\n")
    }
}

pub(crate) fn kind_of(name: &str) -> Option<Kind> {
    let lower = name.to_lowercase();
    if lower.ends_with(INK) {
        return Some(Kind::Ink);
    }
    let ending = lower.rsplit_once('.')?.1;
    match ending {
        "md" => Some(Kind::Text),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => Some(Kind::Image),
        "pdf" => Some(Kind::Pdf),
        "json" => None,
        _ => Some(Kind::File),
    }
}

#[cfg(test)]
mod tests;
