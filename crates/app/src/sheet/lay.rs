use super::shape::{Cast, Mode};
use super::{Chunk, Deco, Desk, Shaped, Sheet};
use gpui::{Bounds, Hsla, Pixels, Point, point, px, size};
use std::ops::Range;
use std::rc::Rc;
use vibenote_core::markdown::{Align, Block, Line, lines, pieces};
use vibenote_lang::t;

pub struct Lay<'a, 'b> {
    pub desk: &'a mut Desk<'b>,
    pub text: &'a str,
    pub width: Pixels,
    pub cursor: Option<usize>,
    pub y: Pixels,
    pub chunks: Vec<Chunk>,
    pub decos: Vec<Deco>,
    pub(super) backs: Vec<Deco>,
    pub(super) lanes: Vec<Bounds<Pixels>>,
    pub(super) align: Align,
    top: Pixels,
}

pub fn lay(text: &str, width: Pixels, cursor: Option<usize>, desk: &mut Desk) -> Sheet {
    let mut lay = Lay {
        desk,
        text,
        width,
        cursor,
        y: px(0.),
        top: px(0.),
        align: Align::Left,
        chunks: Vec::new(),
        decos: Vec::new(),
        backs: Vec::new(),
        lanes: Vec::new(),
    };
    lay.flow(&lines(text));
    let mut decos = lay.backs;
    decos.append(&mut lay.decos);
    let wide = lay.chunks.iter().map(|chunk| chunk.area.right()).chain(decos.iter().map(|deco| deco.area().right())).fold(px(0.), Pixels::max);
    Sheet { chunks: lay.chunks, decos, lanes: lay.lanes, size: size(wide, lay.y) }
}

pub fn lay_plain(text: &str, width: Pixels, cast: Cast, mode: Mode, desk: &mut Desk) -> Sheet {
    let shaped = desk.shape(text, cast, Some(width), mode);
    let size = size(width, shaped.size.height);
    let chunk = Chunk { src: 0..text.len(), area: Bounds::new(Point::default(), size), text: Some(shaped) };
    Sheet { chunks: vec![chunk], decos: Vec::new(), lanes: Vec::new(), size }
}

impl Lay<'_, '_> {
    pub(super) fn flow(&mut self, lines: &[Line]) {
        let before = std::mem::replace(&mut self.top, self.y);
        let mut index = 0;
        while index < lines.len() {
            let line = &lines[index];
            let mut end = index + 1;
            let from = self.mark();
            if let Block::Open(wrap) = line.block {
                let mut depth = 1;
                while end < lines.len() && depth > 0 {
                    depth += matches!(lines[end].block, Block::Open(_)) as i32 - (lines[end].block == Block::Close) as i32;
                    end += 1;
                }
                self.wrapped(wrap, &lines[index + 1..end - 1]);
            } else if line.grouped() {
                end = index + lines[index..].iter().take_while(|next| next.group == line.group && next.grouped()).count();
                self.group(&lines[index..end]);
                self.slide(from);
            } else if line.callout.is_some() {
                let own = |next: &&Line| next.callout.is_some() && !matches!(next.block, Block::Callout { .. });
                end += lines[end..].iter().take_while(own).count();
                self.callout(&lines[index..end]);
            } else if !line.hidden() && !self.unseen(line) {
                self.single(line, px(0.));
                if !matches!(line.block, Block::Text | Block::Heading(_) | Block::Quote { .. } | Block::Contents) {
                    self.slide(from);
                }
            }
            index = end;
        }
        self.top = before;
    }

    fn unseen(&self, line: &Line) -> bool {
        let text = &self.text[line.content..line.range.end];
        let bare = || text.contains("%%") && pieces(text).iter().all(|piece| piece.style.note || text[piece.range.clone()].trim().is_empty());
        self.desk.stage && (line.block == Block::Note || line.block == Block::Text && bare())
    }

    pub fn active(&self, range: &Range<usize>) -> bool {
        self.cursor.is_some_and(|cursor| range.start <= cursor && cursor <= range.end)
    }

    pub fn put(&mut self, src: Range<usize>, at: Point<Pixels>, shaped: Rc<Shaped>, wide: Option<Pixels>) {
        let area = Bounds::new(at, size(wide.unwrap_or(shaped.size.width), shaped.size.height));
        self.chunks.push(Chunk { src, area, text: Some(shaped) });
    }

    pub(super) fn row(&mut self, line: &Line, from: usize, cast: Cast, left: Pixels) -> Pixels {
        let mode = if self.active(&line.range) { Mode::Show } else { Mode::Hide };
        let shaped = self.desk.shape(&self.text[from..line.range.end], cast, Some(self.width - left), mode);
        let (high, first) = (shaped.size.height, shaped.high);
        self.put(from..line.range.end, point(left, self.y), shaped, Some(self.width - left));
        self.y += high;
        first
    }

    pub(super) fn single(&mut self, line: &Line, left: Pixels) {
        let c = self.desk.colors;
        let free = Cast::plain(c.text.into());
        let plain = Cast { align: self.align, ..free };
        let step = |depth: u8, desk: &Desk| left + desk.px(24.) * (depth as f32 + 1.);
        match &line.block {
            Block::Heading(level) => {
                if self.y > self.top {
                    self.y += self.desk.px(if *level < 3 { 12. } else { 8. });
                }
                let from = if self.active(&line.range) { line.range.start } else { line.content };
                self.row(line, from, Cast { align: self.align, ..Cast::heading(*level, c.text.into()) }, left);
                if let Some(chunk) = self.chunks.last_mut() {
                    chunk.src.start = from;
                }
                self.y += self.desk.px(2.);
            }
            Block::Bullet { depth } => {
                let (x, y) = (step(*depth, self.desk), self.y);
                let dot = self.desk.px(if *depth % 2 == 0 { 5.5 } else { 5. });
                let high = self.row(line, line.content, free, x);
                let middle = point(x - self.desk.px(14.), y + high / 2. - dot / 2.);
                let (area, color): (_, Hsla) = (Bounds::new(middle, size(dot, dot)), c.mid.into());
                let round = dot / 2.;
                self.decos.push(if *depth % 2 == 0 { Deco::Fill { area, color, round } } else { Deco::Frame { area, color, round } });
            }
            Block::Number { depth, number } => {
                let (x, y) = (step(*depth, self.desk), self.y);
                let label = self.desk.label(&format!("{number}."), Cast { color: c.mid.into(), ..free });
                let at = point(x - label.width() - self.desk.px(6.), y);
                let high = self.row(line, line.content, free, x);
                self.decos.push(Deco::Label { line: Box::new(label), at, high });
            }
            Block::Task { depth, state } => {
                let (x, y, side) = (step(*depth, self.desk), self.y, self.desk.px(16.));
                let done = matches!(state, 'x' | 'X' | '-');
                let cast = if done { Cast { color: c.low.into(), struck: true, ..free } } else { free };
                let high = self.row(line, line.content, cast, x + self.desk.px(3.));
                let area = Bounds::new(point(x - self.desk.px(21.), y + (high - side) / 2.), size(side, side));
                self.decos.push(Deco::Check { area, state: *state, at: line.range.start });
            }
            Block::Quote { depth } => {
                let (y, x) = (self.y, left + self.desk.px(16.) * *depth as f32);
                self.row(line, line.content, Cast { color: c.mid.into(), ..plain }, x);
                for bar in 0..*depth {
                    let area = Bounds::new(point(left + self.desk.px(16.) * bar as f32, y), size(self.desk.px(3.), self.y - y));
                    self.decos.push(Deco::Fill { area, color: c.main.into(), round: px(0.) });
                }
            }
            Block::Rule if !self.active(&line.range) => {
                let area = Bounds::new(point(left, self.y + self.desk.px(12.)), size(self.width - left, px(1.)));
                self.decos.push(Deco::Fill { area, color: c.track.into(), round: px(0.) });
                self.widget(line.range.clone(), self.desk.px(24.));
            }
            Block::Embed => self.embed(line, left),
            Block::Note => drop(self.row(line, line.range.start, Cast { color: c.low.into(), ..free }, left)),
            Block::Contents if self.active(&line.range) => {
                self.row(line, line.range.start, free, left);
                self.contents(left);
            }
            Block::Contents => self.framed(line, left, |lay| lay.contents(left)),
            _ => match self.alone(line) {
                Some(name) => self.framed(line, left, |lay| lay.file_card(&name, left)),
                None => drop(self.row(line, line.range.start, plain, left)),
            },
        }
    }

    fn alone(&self, line: &Line) -> Option<String> {
        let name = self.text[line.range.clone()].trim().strip_prefix("[[")?.strip_suffix("]]")?;
        let name = name.split('|').next().filter(|name| !name.contains("]]") && !vibenote_dig::ending(name).is_empty())?;
        (!(self.desk.knows)(name) && !self.active(&line.range) && (self.desk.file)(name).is_file()).then(|| name.to_string())
    }

    pub(super) fn framed(&mut self, line: &Line, left: Pixels, draw: impl FnOnce(&mut Self)) {
        let start = self.y;
        draw(self);
        let (end, high) = (self.y, self.y - start);
        self.y = start;
        self.widget(line.range.clone(), high.max(self.desk.px(24.)));
        self.chunks.last_mut().into_iter().for_each(|chunk| chunk.area.origin.x = left);
        self.y = self.y.max(end);
    }

    pub fn widget(&mut self, src: Range<usize>, high: Pixels) {
        let area = Bounds::new(point(px(0.), self.y), size(self.width, high));
        self.chunks.push(Chunk { src, area, text: None });
        self.y += high;
    }

    fn embed(&mut self, line: &Line, left: Pixels) {
        let c = self.desk.colors;
        let whole = self.text;
        let text = whole[line.range.clone()].trim();
        let active = self.active(&line.range);
        if active {
            self.row(line, line.range.start, Cast { align: self.align, ..Cast::plain(c.text.into()) }, left);
        }
        let draw = |lay: &mut Self| {
            if let Some(formula) = text.strip_prefix("$$").and_then(|rest| rest.strip_suffix("$$")) {
                return lay.formula(formula);
            }
            let inner = text.trim_start_matches("![[").trim_end_matches("]]");
            let (name, wide) = match text.starts_with("![[") {
                true => inner.split_once('|').map_or((inner, None), |(name, wide)| (name, wide.split('x').next().and_then(|wide| wide.parse().ok()))),
                false => (text.split_once("](").map_or("", |(_, rest)| rest.trim_end_matches(')')), None),
            };
            lay.attachment(name.trim(), wide, left);
        };
        if active { draw(self) } else { self.framed(line, left, draw) }
    }

    pub fn formula(&mut self, formula: &str) {
        let c = self.desk.colors;
        let letters = self.desk.px(18.);
        match self.desk.pictures.formula(formula.trim(), true, letters, c.text.into(), self.desk.window) {
            Some((image, area, _)) => {
                let left = ((self.width - area.width) / 2.).max(px(0.));
                let area = Bounds::new(point(left, self.y + self.desk.px(8.)), area);
                self.y += area.size.height + self.desk.px(16.);
                self.decos.push(Deco::Picture { area, image });
            }
            None => {
                let line = self.desk.label(t("Formula incomplete"), Cast { size: 13., ..Cast::plain(c.danger.into()) });
                self.decos.push(Deco::Label { line: Box::new(line), at: point(px(0.), self.y), high: self.desk.px(24.) });
                self.y += self.desk.px(24.);
            }
        }
    }

    pub fn back(&mut self, area: Bounds<Pixels>, color: Hsla) {
        self.backs.push(Deco::Fill { area, color, round: self.desk.px(8.) });
    }
}
