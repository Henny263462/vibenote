use super::{Key, Pictures, State, ending_of, load, paged};
use crate::diagram::Drawing;
use crate::theme::Colors;
use gpui::{ImageId, Pixels, RenderImage, Rgba, Size};
use krilla::pdf::{Pdf, PdfDocument};
use resvg::usvg::Tree;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MOST: u32 = 2048;
const FINE: f32 = 3.;

pub enum Art {
    Drawing(Box<Tree>),
    Leaf(PdfDocument, usize),
}

#[derive(Default)]
pub struct Sharp {
    arts: HashMap<ImageId, Art>,
    books: HashMap<PathBuf, Option<PdfDocument>>,
}

impl Sharp {
    fn book(&mut self, path: &Path) -> Option<PdfDocument> {
        let open = || Some(PdfDocument::new(Arc::new(Pdf::new(std::fs::read(paged(path)?).ok()?).ok()?)));
        self.books.entry(path.into()).or_insert_with(open).clone()
    }
}

impl Pictures {
    pub fn sharp() -> Self {
        Self { sharp: Some(Sharp::default()), ..Self::default() }
    }

    pub fn fine(&self, scale: f32) -> f32 {
        if self.sharp.is_some() { FINE } else { scale }
    }

    pub fn art(&self, image: &RenderImage) -> Option<&Art> {
        self.sharp.as_ref()?.arts.get(&image.id)
    }

    fn keep(&mut self, image: &RenderImage, art: Option<Art>) {
        if let (Some(sharp), Some(art)) = (&mut self.sharp, art) {
            sharp.arts.insert(image.id, art);
        }
    }

    pub(super) fn load_now(&mut self, key: Key) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
        let key = Key { side: key.side.min(MOST), ..key };
        if let Some(state) = self.files.get(&key) {
            return if let State::Ready(image, natural) = state { Some((image.clone(), *natural)) } else { None };
        }
        let Some((image, natural)) = load(&key) else {
            self.files.insert(key, State::Broken);
            return None;
        };
        let name = ending_of(&key.path);
        let art = match () {
            _ if vibenote_dig::is_paged(&name) => {
                self.sharp.as_mut().and_then(|sharp| sharp.book(&key.path)).map(|book| Art::Leaf(book, key.page as usize))
            }
            _ if name.to_lowercase().ends_with(".svg") => crate::vector::tree(&key.path).map(|tree| Art::Drawing(Box::new(tree))),
            _ => None,
        };
        self.keep(&image, art);
        self.files.insert(key, State::Ready(image.clone(), natural));
        Some((image, natural))
    }

    pub(super) fn keep_diagram(&mut self, text: &str, c: &Colors, drawing: &Drawing) {
        if let (true, Ok((image, _))) = (self.sharp.is_some(), drawing) {
            self.keep(image, crate::diagram::tree(text, c).ok().map(|tree| Art::Drawing(Box::new(tree))));
        }
    }

    pub(super) fn keep_formula(&mut self, text: &str, display: bool, letters: Pixels, color: Rgba, image: &RenderImage) {
        if self.sharp.is_some() {
            self.keep(image, crate::formula::tree(text, display, letters, color).map(|tree| Art::Drawing(Box::new(tree))));
        }
    }
}
