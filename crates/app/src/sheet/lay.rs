use super::shape::{Cast, Mode};
use super::{Chunk, Deco, Desk, Shaped, Sheet};
use gpui::{Bounds, Hsla, Pixels, Point, point, px, size};
use std::ops::Range;
use std::rc::Rc;
use vibenote_core::markdown::{Block, Line, lines};
use vibenote_lang::t;

pub struct Lay<'a, 'b> {
    pub desk: &'a mut Desk<'b>,
    pub text: &'a str,
    pub width: Pixels,
    pub cursor: Option<usize>,
    pub y: Pixels,
    pub chunks: Vec<Chunk>,
    pub decos: Vec<Deco>,
    backs: Vec<Deco>,
}

pub fn lay(text: &str, width: Pixels, cursor: Option<usize>, desk: &mut Desk) -> Sheet {
    let mut lay = Lay { desk, text, width, cursor, y: px(0.), chunks: Vec::new(), decos: Vec::new(), backs: Vec::new() };
    let lines = lines(text);
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        let mut end = index + 1;
        if line.grouped() {
            end = index + lines[index..].iter().take_while(|next| next.group == line.group && next.grouped()).count();
            lay.group(&lines[index..end]);
        } else if line.callout.is_some() {
            end = index
                + 1
                + lines[index + 1..].iter().take_while(|next| next.callout.is_some() && !matches!(next.block, Block::Callout { .. })).count();
            lay.callout(&lines[index..end]);
        } else {
            lay.single(line, px(0.));
        }
        index = end;
    }
    let mut decos = lay.backs;
    decos.append(&mut lay.decos);
    let wide = lay.chunks.iter().map(|chunk| chunk.area.right()).chain(decos.iter().map(|deco| deco.area().right())).fold(px(0.), Pixels::max);
    Sheet { chunks: lay.chunks, decos, size: size(wide, lay.y) }
}

pub fn lay_plain(text: &str, width: Pixels, cast: Cast, mode: Mode, desk: &mut Desk) -> Sheet {
    let shaped = desk.shape(text, cast, Some(width), mode);
    let size = size(width, shaped.size.height);
    let chunk = Chunk { src: 0..text.len(), area: Bounds::new(Point::default(), size), text: Some(shaped) };
    Sheet { chunks: vec![chunk], decos: Vec::new(), size }
}

impl Lay<'_, '_> {
    pub fn active(&self, range: &Range<usize>) -> bool {
        self.cursor.is_some_and(|cursor| range.start <= cursor && cursor <= range.end)
    }

    pub fn put(&mut self, src: Range<usize>, at: Point<Pixels>, shaped: Rc<Shaped>, wide: Option<Pixels>) {
        let area = Bounds::new(at, size(wide.unwrap_or(shaped.size.width), shaped.size.height));
        self.chunks.push(Chunk { src, area, text: Some(shaped) });
    }

    fn row(&mut self, line: &Line, from: usize, cast: Cast, left: Pixels) -> Pixels {
        let mode = if self.active(&line.range) { Mode::Show } else { Mode::Hide };
        let shaped = self.desk.shape(&self.text[from..line.range.end], cast, Some(self.width - left), mode);
        let (high, first) = (shaped.size.height, shaped.high);
        self.put(from..line.range.end, point(left, self.y), shaped, Some(self.width - left));
        self.y += high;
        first
    }

    fn single(&mut self, line: &Line, left: Pixels) {
        let c = self.desk.colors;
        let plain = Cast::plain(c.text.into());
        let step = |depth: u8, desk: &Desk| left + desk.px(24.) * (depth as f32 + 1.);
        match &line.block {
            Block::Heading(level) => {
                if self.y > px(0.) {
                    self.y += self.desk.px(if *level < 3 { 12. } else { 8. });
                }
                let from = if self.active(&line.range) { line.range.start } else { line.content };
                self.row(line, from, Cast::heading(*level, c.text.into()), left);
                if let Some(chunk) = self.chunks.last_mut() {
                    chunk.src.start = from;
                }
                self.y += self.desk.px(2.);
            }
            Block::Bullet { depth } => {
                let (x, y) = (step(*depth, self.desk), self.y);
                let dot = self.desk.px(if *depth % 2 == 0 { 5.5 } else { 5. });
                let high = self.row(line, line.content, plain, x);
                let middle = point(x - self.desk.px(14.), y + high / 2. - dot / 2.);
                let (area, color): (_, Hsla) = (Bounds::new(middle, size(dot, dot)), c.mid.into());
                let round = dot / 2.;
                self.decos.push(if *depth % 2 == 0 { Deco::Fill { area, color, round } } else { Deco::Frame { area, color, round } });
            }
            Block::Number { depth, number } => {
                let (x, y) = (step(*depth, self.desk), self.y);
                let label = self.desk.label(&format!("{number}."), Cast { color: c.mid.into(), ..plain });
                let at = point(x - label.width() - self.desk.px(6.), y);
                let high = self.row(line, line.content, plain, x);
                self.decos.push(Deco::Label { line: Box::new(label), at, high });
            }
            Block::Task { depth, state } => {
                let (x, y, side) = (step(*depth, self.desk), self.y, self.desk.px(16.));
                let done = matches!(state, 'x' | 'X' | '-');
                let cast = if done { Cast { color: c.low.into(), struck: true, ..plain } } else { plain };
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
            _ => {
                self.row(line, line.range.start, plain, left);
            }
        }
    }

    pub fn widget(&mut self, src: Range<usize>, high: Pixels) {
        let area = Bounds::new(point(px(0.), self.y), size(self.width, high));
        self.chunks.push(Chunk { src, area, text: None });
        self.y += high;
    }

    fn embed(&mut self, line: &Line, left: Pixels) {
        let c = self.desk.colors;
        let text = self.text[line.range.clone()].trim();
        let active = self.active(&line.range);
        if active {
            self.row(line, line.range.start, Cast::plain(c.text.into()), left);
        }
        let start = self.y;
        if let Some(formula) = text.strip_prefix("$$").and_then(|rest| rest.strip_suffix("$$")) {
            self.formula(formula);
        } else {
            let inner = text.trim_start_matches("![[").trim_end_matches("]]");
            let (name, wide) = match text.starts_with("![[") {
                true => inner.split_once('|').map_or((inner, None), |(name, wide)| (name, wide.split('x').next().and_then(|wide| wide.parse().ok()))),
                false => (text.split_once("](").map_or("", |(_, rest)| rest.trim_end_matches(')')), None),
            };
            self.attachment(name.trim(), wide, left);
        }
        if !active {
            let (end, high) = (self.y, self.y - start);
            self.y = start;
            self.widget(line.range.clone(), high.max(self.desk.px(24.)));
            self.y = self.y.max(end);
        }
    }

    fn attachment(&mut self, name: &str, wide: Option<f32>, left: Pixels) {
        let c = self.desk.colors;
        let file = (self.desk.file)(name);
        let room = self.width - left;
        let limit = wide.map_or(room, |wide| self.desk.px(wide).min(room));
        if vibenote_picture(name) && file.is_file() {
            if let Some((image, natural)) = self.desk.pictures.file(&file, limit, self.desk.window) {
                let natural = natural.map(|side| px(side.as_f32() * self.desk.zoom));
                let wide = if wide.is_some() { limit } else { natural.width.min(room) };
                let high = natural.height * (wide / natural.width.max(px(1.)));
                let area = Bounds::new(point(left, self.y + self.desk.px(4.)), size(wide, high));
                self.decos.push(Deco::Picture { area, image });
                self.y += high + self.desk.px(8.);
            } else {
                self.y += self.desk.px(120.);
            }
            return;
        }
        let found = (self.desk.excerpt)(name);
        let missing = found.is_none() && !file.is_file();
        let (title, body) = found.unwrap_or_else(|| (name.to_string(), if missing { t("Not found").into() } else { t("Attachment").into() }));
        let (pad, top) = (self.desk.px(14.), self.y + self.desk.px(4.));
        let head = self.desk.shape(&title, Cast { weight: 600., ..Cast::plain(c.text.into()) }, Some(room - pad * 2.), Mode::Raw);
        let body = self.desk.shape(&body, Cast { size: 13.5, high: 21., ..Cast::plain(c.mid.into()) }, Some(room - pad * 2.), Mode::Hide);
        let high = head.size.height + body.size.height + pad * 1.5;
        let area = Bounds::new(point(left, top), size(room, high));
        self.decos.push(Deco::Fill { area, color: c.panel.into(), round: self.desk.px(8.) });
        self.decos.push(Deco::Frame { area, color: c.line.into(), round: self.desk.px(8.) });
        for (shaped, y) in [(head.clone(), pad * 0.7), (body, pad * 0.7 + head.size.height)] {
            self.chunks.push(Chunk { src: usize::MAX..usize::MAX, area: Bounds::new(point(left + pad, top + y), shaped.size), text: Some(shaped) });
        }
        self.decos.push(Deco::Card { area, target: name.into() });
        self.y = top + high + self.desk.px(4.);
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

    fn callout(&mut self, lines: &[Line]) {
        let c = self.desk.colors;
        let kind = lines[0].callout.clone().unwrap_or_default();
        let (color, name, title) = kind_of(&kind, &c);
        let (pad, start) = (self.desk.px(14.), self.y + self.desk.px(4.));
        self.y = start + self.desk.px(10.);
        let side = self.desk.px(17.);
        let left = pad + side + self.desk.px(8.);
        let area = Bounds::new(point(pad, self.y + self.desk.px(3.5)), size(side, side));
        self.decos.push(Deco::Icon { area, name, color });
        let head = Cast { weight: 650., ..Cast::plain(color) };
        self.width -= pad;
        if lines[0].content == lines[0].range.end && !self.active(&lines[0].range) {
            let line = self.desk.label(title, head);
            self.decos.push(Deco::Label { line: Box::new(line), at: point(left, self.y), high: self.desk.px(24.) });
        }
        self.row(&lines[0], lines[0].content, head, left);
        for line in &lines[1..] {
            self.row(line, line.content, Cast::plain(c.text.into()), left);
        }
        self.width += pad;
        self.y += self.desk.px(10.);
        let area = Bounds::new(point(px(0.), start), size(self.width, self.y - start));
        self.backs.push(Deco::Fill { area, color: color.opacity(0.1), round: self.desk.px(8.) });
        self.y += self.desk.px(4.);
    }

    pub fn back(&mut self, area: Bounds<Pixels>, color: Hsla) {
        self.backs.push(Deco::Fill { area, color, round: self.desk.px(8.) });
    }
}

pub fn vibenote_picture(name: &str) -> bool {
    let ending = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"].contains(&ending.as_str())
}

fn kind_of(kind: &str, c: &crate::theme::Colors) -> (Hsla, &'static str, &'static str) {
    match kind {
        "tip" | "hint" | "tipp" => (c.ok.into(), "bulb", t("Tip")),
        "success" | "check" | "done" => (c.ok.into(), "check", t("Done")),
        "warning" | "attention" | "caution" | "achtung" => (c.number.into(), "warn", t("Warning")),
        "danger" | "error" | "bug" | "fail" | "failure" => (c.danger.into(), "warn", t("Danger")),
        "question" | "help" | "faq" | "frage" => (c.number.into(), "help", t("Question")),
        "quote" | "cite" | "zitat" => (c.mid.into(), "quote", t("Quote")),
        "todo" => (c.info.into(), "task", t("Task")),
        "example" | "beispiel" => (c.word.into(), "list", t("Example")),
        "important" | "wichtig" => (c.accent.into(), "fire", t("Important")),
        _ => (c.info.into(), "info", t("Note")),
    }
}
