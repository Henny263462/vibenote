use anyhow::Result;
use std::path::{Path, PathBuf};
use vibenote_core::model::{ASSETS, INK, Ink, Item, Kind, LAYOUT, Layout, Stroke};
use vibenote_core::names::{free, slug};
use vibenote_core::page::LOOSE;
use vibenote_core::{files, ids};

pub struct Board {
    place: PathBuf,
    items: Vec<Item>,
    strokes: Vec<Stroke>,
}

impl Board {
    pub fn new(root: &Path, path: &str) -> Result<Self> {
        let place = root.join(path);
        std::fs::create_dir_all(&place)?;
        Ok(Self { place, items: Vec::new(), strokes: Vec::new() })
    }

    pub fn text(&mut self, text: &str, spot: [f32; 2], wide: f32) -> Result<()> {
        if text.trim().is_empty() {
            return Ok(());
        }
        let name = free(&self.place, &slug(text.lines().next().unwrap_or_default()), ".md");
        files::write(&self.place.join(&name), text.as_bytes())?;
        self.put(Item { w: Some(wide.max(60.)), ..Item::new(Kind::Text, name, spot[0], spot[1]) });
        Ok(())
    }

    pub fn file(&mut self, name: &str, data: &[u8], kind: Kind, spot: [f32; 2], size: [f32; 2]) -> Result<()> {
        let folder = self.place.join(ASSETS);
        let (stem, ending) = name.rsplit_once('.').unwrap_or((name, "bin"));
        let name = free(&folder, stem, &format!(".{}", ending.to_lowercase()));
        files::write(&folder.join(&name), data)?;
        self.refer(&format!("{ASSETS}/{name}"), kind, spot, size);
        Ok(())
    }

    pub fn refer(&mut self, src: &str, kind: Kind, spot: [f32; 2], size: [f32; 2]) {
        let mut item = Item::new(kind, src, spot[0], spot[1]);
        (item.w, item.h) = (Some(size[0]), Some(size[1]));
        item.page = (kind == Kind::Pdf).then_some(1);
        self.put(item);
    }

    fn put(&mut self, item: Item) {
        self.items.push(Item { z: self.items.len() as i64 + 1, ..item });
    }

    pub fn stroke(&mut self, stroke: Stroke) {
        self.strokes.push(Stroke { id: ids::fresh(), ..stroke });
    }

    pub fn finish(self, title: &str) -> Result<()> {
        let Self { place, mut items, strokes } = self;
        if !strokes.is_empty() {
            let name = format!("zeichnung{INK}");
            files::write_json(&place.join(&name), &Ink { format: "vibenote/ink@1".into(), strokes, ..Ink::default() })?;
            items.push(Item { z: items.len() as i64 + 1, ..Item::new(Kind::Ink, name, 0., 0.) });
        }
        let mut layout = Layout { title: title.into(), items, ..Layout::default() };
        layout.rest.insert(LOOSE.into(), true.into());
        files::write_json(&place.join(LAYOUT), &layout)
    }
}
