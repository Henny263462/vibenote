mod adopt;
mod blend;
pub mod doc;
mod front;
pub mod history;
mod keep;
mod leaf;
mod live;
mod tag;
mod take;

pub use blend::{Scene, Strokes};
pub use front::{moment, take};
pub use history::Version;
pub use leaf::thing;
pub use live::{Swap, swaps};
pub use take::{Done, LOOSE, rehome};

use crate::files;
use crate::model::{INK, Ink, Item, Kind, LAYOUT, Layout, Stroke};
use crate::vault::{Form, Vault, title};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const DOC_WIDTH: f32 = 720.;
pub const MAIN: &str = "doc";
pub const TEXT_WIDTH: f32 = 480.;

#[derive(Clone, Debug)]
pub struct Page {
    pub path: String,
    pub form: Form,
    pub shared: bool,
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
    pub raw: Arc<str>,
    pub others: Vec<String>,
}

impl Page {
    pub fn load(vault: &Vault, path: &str) -> Result<Self> {
        let place = vault.at(path);
        if place.is_file() {
            return leaf::load(vault, path);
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
        let disk = Disk { texts: texts.clone(), strokes: strokes.clone(), inks, ink, layout: Some(saved), assets, ..Disk::default() };
        Ok(Self { path: path.into(), form: Form::Board, shared: false, layout, texts, strokes, disk })
    }

    pub fn blank(vault: &Vault, path: &str) -> Self {
        leaf::parse(vault, path, String::new())
    }

    pub fn text(&self, item: &Item) -> Option<&Arc<str>> {
        self.texts.get(&item.src)
    }

    pub fn append(&mut self, row: &str) {
        let main = self.layout.items.iter().find(|item| item.kind == Kind::Text).map(|item| item.id.clone());
        let id = main.unwrap_or_else(|| self.begin([0., 0.]));
        let Some(src) = self.item(&id).map(|item| item.src.clone()) else { return };
        let old = self.texts.get(&src).map_or("", |text| text.trim_end());
        let new = if old.is_empty() { row.to_string() } else { format!("{old}\n{row}") };
        self.texts.insert(src, new.into());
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
        if self.form == Form::Doc {
            item.id = self.fresh();
            item.src = item.id.clone();
        }
        item.z = self.top() + 1;
        self.texts.insert(item.src.clone(), text.into());
        let id = item.id.clone();
        self.layout.items.push(item);
        id
    }

    pub fn begin(&mut self, spot: [f32; 2]) -> String {
        if self.form == Form::Board || self.layout.items.iter().any(|item| item.kind == Kind::Text) {
            return self.add_text("", spot[0], spot[1]);
        }
        self.texts.insert(String::new(), "".into());
        self.layout.items.push(Item { x: spot[0], y: spot[1], ..leaf::main_item() });
        MAIN.into()
    }

    pub fn limit(&self, item: &Item) -> f32 {
        item.w.unwrap_or(if self.is_main(&item.id) { DOC_WIDTH } else { TEXT_WIDTH })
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
            || self.disk.layout.as_ref().is_none_or(|old| !self.is_like(old))
    }

    fn is_like(&self, old: &Layout) -> bool {
        let language = |layout: &Layout| layout.rest.get(leaf::LANGUAGE).cloned();
        old.items == self.layout.items && old.background == self.layout.background && language(old) == language(&self.layout)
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
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => Some(Kind::Image),
        "pdf" => Some(Kind::Pdf),
        "json" => None,
        _ => Some(Kind::File),
    }
}

#[cfg(test)]
mod leaves;
#[cfg(test)]
mod tests;
