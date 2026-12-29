mod code;
mod lay;
mod paint;
mod place;
mod shape;
mod table;

use crate::pictures::Pictures;
use crate::theme::Colors;
use gpui::{Bounds, Hsla, Pixels, Point, RenderImage, ShapedLine, Size, Window, WrappedLine, px};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use vibenote_core::markdown::Target;

pub struct Sheet {
    pub chunks: Vec<Chunk>,
    pub decos: Vec<Deco>,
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
    pub targets: Vec<(Range<usize>, Target)>,
    pub chips: Vec<(Range<usize>, Hsla)>,
    pub formulas: Vec<(usize, Arc<RenderImage>, Size<Pixels>, Pixels)>,
    pub high: Pixels,
    pub size: Size<Pixels>,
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
    Label { line: Box<ShapedLine>, at: Point<Pixels>, high: Pixels },
    Check { area: Bounds<Pixels>, state: char, at: usize },
    Picture { area: Bounds<Pixels>, image: Arc<RenderImage> },
    Icon { area: Bounds<Pixels>, name: &'static str, color: Hsla },
    Card { area: Bounds<Pixels>, target: String },
}

impl Deco {
    pub fn area(&self) -> Bounds<Pixels> {
        match self {
            Self::Fill { area, .. } | Self::Frame { area, .. } | Self::Check { area, .. } => *area,
            Self::Picture { area, .. } | Self::Icon { area, .. } | Self::Card { area, .. } => *area,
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
    pub names: u64,
    pub shapes: &'a mut Shapes,
    pub pictures: &'a mut Pictures,
    pub knows: &'a dyn Fn(&str) -> bool,
    pub excerpt: &'a dyn Fn(&str) -> Option<(String, String)>,
    pub file: &'a dyn Fn(&str) -> std::path::PathBuf,
}

impl Desk<'_> {
    pub fn px(&self, value: f32) -> Pixels {
        px(value * self.zoom * self.letters)
    }
}

pub use lay::{lay, lay_plain, vibenote_picture};
pub use paint::icon;
pub use shape::{Cast, Mode, face};
