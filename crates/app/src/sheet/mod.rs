mod callout;
mod code;
mod columns;
mod fence;
mod files;
mod grid;
mod lay;
mod paint;
mod place;
mod shape;
mod sound;
mod stand;
mod table;

use crate::canvas::Words;
use crate::chart::Figure;
use crate::pictures::Pictures;
use crate::theme::Colors;
use gpui::{Bounds, Hsla, Pixels, Point, RenderImage, Size, Window, WrappedLine, px};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use vibenote_core::markdown::{Align, Target};

pub struct Sheet {
    pub chunks: Vec<Chunk>,
    pub decos: Vec<Deco>,
    pub lanes: Vec<Bounds<Pixels>>,
    pub size: Size<Pixels>,
}

pub struct Chunk {
    pub src: Range<usize>,
    pub area: Bounds<Pixels>,
    pub text: Option<Rc<Shaped>>,
}

pub struct Shaped {
    pub line: WrappedLine,
    pub parts: Vec<Part>,
    pub inks: Vec<(usize, Hsla)>,
    pub targets: Vec<(Range<usize>, Target)>,
    pub chips: Vec<(Range<usize>, Hsla)>,
    pub formulas: Vec<(usize, Arc<RenderImage>, Size<Pixels>, Pixels)>,
    pub rules: Vec<Rule>,
    pub badges: Vec<stand::Badge>,
    pub align: Align,
    pub rows: Vec<(Pixels, Pixels)>,
    pub high: Pixels,
    pub size: Size<Pixels>,
}

pub struct Rule {
    pub range: Range<usize>,
    pub color: Hsla,
    pub struck: bool,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub src: Range<usize>,
    pub shown: Range<usize>,
    pub whole: bool,
}

pub enum Deco {
    Fill { area: Bounds<Pixels>, color: Hsla, round: Pixels },
    Frame { area: Bounds<Pixels>, color: Hsla, round: Pixels },
    Label { line: Box<Words>, at: Point<Pixels>, high: Pixels },
    Check { area: Bounds<Pixels>, state: char, at: usize },
    Picture { area: Bounds<Pixels>, image: Arc<RenderImage> },
    Icon { area: Bounds<Pixels>, name: &'static str, color: Hsla },
    Hot { area: Bounds<Pixels>, act: Act },
    Chart { area: Bounds<Pixels>, figure: Rc<Figure> },
    Sound { area: Bounds<Pixels>, name: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Page(String),
    File(String),
    Turn(String, usize),
    Whole(String),
    Widen(usize, usize, f32),
    Column(usize),
    Row(usize),
    Grow(usize, bool),
    Chart(usize, usize),
    Fold(usize),
    Jump(usize),
    When(usize),
    Sound(String),
}

impl Deco {
    pub fn moved(mut self, by: Point<Pixels>) -> Self {
        match &mut self {
            Self::Fill { area, .. } | Self::Frame { area, .. } | Self::Check { area, .. } => area.origin += by,
            Self::Picture { area, .. } | Self::Icon { area, .. } | Self::Hot { area, .. } | Self::Chart { area, .. } | Self::Sound { area, .. } => {
                area.origin += by
            }
            Self::Label { at, .. } => *at += by,
        }
        self
    }

    pub fn area(&self) -> Bounds<Pixels> {
        match self {
            Self::Fill { area, .. } | Self::Frame { area, .. } | Self::Check { area, .. } => *area,
            Self::Picture { area, .. } | Self::Icon { area, .. } | Self::Hot { area, .. } | Self::Chart { area, .. } | Self::Sound { area, .. } => {
                *area
            }
            Self::Label { line, at, high } => Bounds::new(*at, gpui::size(line.width(), *high)),
        }
    }
}

#[derive(Default)]
pub struct Shapes {
    now: HashMap<u64, Rc<Shaped>>,
    before: HashMap<u64, Rc<Shaped>>,
}

impl Shapes {
    pub fn turn(&mut self) {
        if self.now.len() > 4000 {
            self.before = std::mem::take(&mut self.now);
        }
    }
}

pub struct Desk<'a> {
    pub window: &'a mut Window,
    pub colors: Colors,
    pub zoom: f32,
    pub letters: f32,
    pub font: &'a str,
    pub names: u64,
    pub shapes: &'a mut Shapes,
    pub pictures: &'a mut Pictures,
    pub knows: &'a dyn Fn(&str) -> bool,
    pub excerpt: &'a dyn Fn(&str) -> Option<(String, String)>,
    pub turned: &'a BTreeMap<String, usize>,
    pub deep: u8,
    pub stage: bool,
    pub file: &'a dyn Fn(&str) -> std::path::PathBuf,
}

impl Desk<'_> {
    pub fn px(&self, value: f32) -> Pixels {
        px(value * self.zoom * self.letters)
    }
}

pub use files::{badge, is_shown, size_of, vibenote_picture};
pub use grid::FILLS;
pub use lay::{lay, lay_plain};
pub use paint::Alive;
pub use shape::{Cast, Mode, face};
pub use sound::{Card, Key, key_at, share};
pub use stand::{HIGHS, high_color, stamp_of};
