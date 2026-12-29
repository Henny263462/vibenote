use super::stand::{Badge, Stand, stands};
use super::{Desk, Part, Rule, Shaped};
use crate::canvas::Words;
use crate::theme::{FONT, LOWERED, MONO, RAISED};
use crate::tones;
use gpui::{Font, FontStyle, FontWeight, Hsla, Pixels, Rgba, SharedString, StrikethroughStyle, TextRun, UnderlineStyle, font, px, size};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use vibenote_core::markdown::{Align, Lift, Piece, Style, Target, Tint, pieces};

#[derive(Clone, Copy, PartialEq)]
pub struct Cast {
    pub mono: bool,
    pub weight: f32,
    pub size: f32,
    pub high: f32,
    pub color: Hsla,
    pub struck: bool,
    pub align: Align,
    pub joint: bool,
    pub signs: bool,
}

impl Cast {
    pub fn plain(color: Hsla) -> Self {
        Self { mono: false, weight: 400., size: 15., high: 24., color, struck: false, align: Align::Left, joint: false, signs: false }
    }

    pub fn heading(level: u8, color: Hsla) -> Self {
        let (size, high) = [(27., 36.), (22., 31.), (18.5, 27.), (16.5, 25.), (15., 24.), (14., 23.)][(level.clamp(1, 6) - 1) as usize];
        Self { weight: if level < 4 { 700. } else { 650. }, size, high, ..Self::plain(color) }
    }

    pub fn code(color: Hsla) -> Self {
        Self { mono: true, size: 13., high: 21., ..Self::plain(color) }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Hide,
    Show,
    Raw,
}

fn solid(Tint([r, g, b]): Tint) -> Rgba {
    let part = |value: u8| value as f32 / 255.;
    Rgba { r: part(r), g: part(g), b: part(b), a: 1. }
}

pub fn face(mono: bool) -> Font {
    if mono { Font { features: gpui::FontFeatures::disable_ligatures(), ..font(MONO) } } else { font(FONT) }
}

#[derive(Default)]
pub(super) struct Press {
    pub(super) text: String,
    runs: Vec<TextRun>,
    parts: Vec<Part>,
    targets: Vec<(std::ops::Range<usize>, Target)>,
    chips: Vec<(std::ops::Range<usize>, Hsla)>,
    rules: Vec<Rule>,
    pub(super) badges: Vec<Badge>,
}

impl Press {
    fn lift_rules(&mut self) {
        let mut start = 0;
        for run in &mut self.runs {
            let range = start..start + run.len;
            start = range.end;
            let under = run.underline.take().and_then(|line| line.color).map(|color| (color, false));
            let struck = run.strikethrough.take().and_then(|line| line.color).map(|color| (color, true));
            self.rules.extend(under.into_iter().chain(struck).map(|(color, struck)| Rule { range: range.clone(), color, struck }));
        }
    }

    pub(super) fn add(&mut self, src: std::ops::Range<usize>, shown: &str, whole: bool, mut run: TextRun) {
        let start = self.text.len();
        let chip = run.background_color.take();
        self.text.push_str(shown);
        self.parts.push(Part { src, shown: start..self.text.len(), whole });
        if !shown.is_empty() {
            self.runs.push(TextRun { len: shown.len(), ..run });
            match (chip, self.chips.last_mut()) {
                (Some(chip), Some((range, color))) if *color == chip && range.end == start => range.end = self.text.len(),
                (Some(chip), _) => self.chips.push((start..self.text.len(), chip)),
                _ => {}
            }
        }
    }
}

impl Desk<'_> {
    pub fn shape(&mut self, text: &str, cast: Cast, width: Option<Pixels>, mode: Mode) -> Rc<Shaped> {
        self.stand_in(text, None, cast, width, mode)
    }

    pub fn stand_in(&mut self, text: &str, long: Option<usize>, cast: Cast, width: Option<Pixels>, mode: Mode) -> Rc<Shaped> {
        let mut hasher = DefaultHasher::new();
        (text, long, cast.mono, cast.weight.to_bits(), cast.size.to_bits(), cast.struck, mode as u8, cast.align as u8, cast.joint, self.stage)
            .hash(&mut hasher);
        (width.map(|width| width.as_f32().to_bits()), self.zoom.to_bits(), self.letters.to_bits(), self.colors.dark, self.names, self.font)
            .hash(&mut hasher);
        cast.signs.then(|| vibenote_core::now().date()).hash(&mut hasher);
        [cast.color.h, cast.color.s, cast.color.l, cast.color.a].map(f32::to_bits).hash(&mut hasher);
        let key = hasher.finish();
        if let Some(found) = self.shapes.now.get(&key).or_else(|| self.shapes.before.get(&key)).cloned() {
            self.shapes.now.insert(key, found.clone());
            return found;
        }
        let mut shaped = self.press(text, cast, width, mode);
        if let Some(long) = long {
            shaped.parts = vec![Part { src: 0..long, shown: 0..shaped.line.len(), whole: true }];
        }
        let shaped = Rc::new(shaped);
        self.shapes.now.insert(key, shaped.clone());
        shaped
    }

    fn press(&mut self, text: &str, cast: Cast, width: Option<Pixels>, mode: Mode) -> Shaped {
        let mut press = Press::default();
        let mut formulas = Vec::new();
        let letters = self.px(cast.size);
        let mut high = self.px(cast.high);
        let list = if mode == Mode::Raw {
            vec![Piece { range: 0..text.len(), style: Style::default(), mark: false, tag: false, target: None }]
        } else {
            pieces(text)
        };
        let stands = stands(text, cast, mode);
        let due =
            stands.iter().find_map(|(_, stand)| if let Stand::Sign(vibenote_core::tasks::Sign::Due(day), _) = stand { Some(*day) } else { None });
        for piece in list {
            let run = self.run(&piece, cast);
            if piece.tag || piece.mark && mode == Mode::Hide || piece.style.note && self.stage {
                press.add(piece.range, "", false, run);
                continue;
            }
            if let (Some(Target::Math(formula)), Mode::Hide) = (&piece.target, mode)
                && let Some((image, area, drop)) = self.pictures.formula(formula, false, letters, cast.color, self.window)
            {
                let space = self.window.text_system().layout_width(self.window.text_system().resolve_font(&run.font), letters, '\u{a0}');
                let count = (area.width / space).ceil().max(1.) as usize;
                formulas.push((press.text.len(), image, area, drop));
                high = high.max(area.height + self.px(6.));
                press.add(piece.range, &"\u{a0}".repeat(count), true, run);
                continue;
            }
            let inside = |range: &std::ops::Range<usize>| piece.range.start <= range.start && range.end <= piece.range.end;
            let mut from = piece.range.start;
            for (range, stand) in stands.iter().filter(|(range, _)| inside(range)) {
                press.add(from..range.start, &text[from..range.start], false, run.clone());
                self.stand(&mut press, text, (range.clone(), stand), due, cast, run.clone());
                from = range.end;
            }
            if from > piece.range.start {
                press.add(from..piece.range.end, &text[from..piece.range.end], false, run);
                continue;
            }
            let start = press.text.len();
            let mut at = piece.range.start;
            for (index, part) in text[piece.range.clone()].split('\t').enumerate() {
                if index > 0 {
                    press.add(at..at + 1, "    ", true, run.clone());
                    at += 1;
                }
                if !part.is_empty() {
                    press.add(at..at + part.len(), part, false, run.clone());
                    at += part.len();
                }
            }
            if let Some(target) = piece.target.filter(|_| !piece.mark) {
                press.targets.push((start..press.text.len(), target));
            }
        }
        if mode == Mode::Raw && cast.mono {
            super::code::color(&press.text, &mut press.runs, &self.colors);
        } else if mode == Mode::Raw && text.starts_with('=') {
            super::grid::tint(&press.text, &mut press.runs, self.colors.dark);
        }
        press.lift_rules();
        let mut end = 0;
        let inks = press.runs.iter().map(|run| {
            end += run.len;
            (end, run.color)
        });
        let inks = inks.collect();
        let shown = SharedString::from(press.text);
        let mut lines = self.window.text_system().shape_text(shown, letters, &press.runs, width, None).unwrap_or_default();
        let line = if lines.is_empty() { Default::default() } else { lines.remove(0) };
        let rows = line.wrap_boundaries().len() + 1;
        let spread = rows > 1 || cast.align != Align::Left;
        let wide = if spread { width.unwrap_or(line.width()) } else { line.width() };
        let Press { parts, targets, chips, rules, badges, .. } = press;
        let mut shaped = Shaped {
            size: size(wide, high * rows as f32),
            high,
            line,
            parts,
            inks,
            targets,
            chips,
            formulas,
            rules,
            badges,
            align: cast.align,
            rows: Vec::new(),
        };
        shaped.settle();
        shaped
    }

    fn run(&self, piece: &Piece, cast: Cast) -> TextRun {
        let (c, style) = (&self.colors, piece.style);
        let mut font = match style.lift {
            Lift::None if cast.mono || style.code || self.font.is_empty() => face(cast.mono || style.code),
            Lift::None => font(self.font.to_string()),
            Lift::Up => font(RAISED),
            Lift::Down => font(LOWERED),
        };
        font.weight = FontWeight(if style.bold { cast.weight.max(700.) } else { cast.weight });
        if style.italic {
            font.style = FontStyle::Italic;
        }
        let tinted = |tint: Tint| tones::readable(solid(tint), c.dark, c.panel).into();
        let mut color = style.color.map_or(cast.color, tinted);
        let mut back = if style.code {
            Some(c.chip.into())
        } else {
            style.glow.map(|tint| tones::glow(solid(tint), c.dark).into()).or(style.marked.then(|| c.marked.into()))
        };
        let mut under = style.under.then_some(color);
        match &piece.target {
            _ if piece.mark => color = c.faint.into(),
            _ if style.note => color = c.low.into(),
            Some(Target::Page(page)) if (self.knows)(page) => color = c.accent.into(),
            Some(Target::Page(_)) => (color, under) = (c.low.into(), Some(c.track.into())),
            Some(Target::Url(_)) => (color, under) = (c.accent.into(), Some(c.accent_line.into())),
            Some(Target::Tag(_)) => (color, back) = (c.accent.into(), Some(c.soft.into())),
            Some(Target::Note(_) | Target::Math(_) | Target::Embed(_)) => color = c.accent.into(),
            None => {}
        }
        let struck = style.strike || cast.struck;
        TextRun {
            len: 0,
            font,
            color,
            background_color: back,
            underline: under.map(|color| UnderlineStyle { color: Some(color), thickness: px(1.), wavy: false }),
            strikethrough: struck.then(|| StrikethroughStyle { color: Some(color), thickness: px(1.) }),
        }
    }

    pub fn label(&mut self, text: &str, cast: Cast) -> Words {
        let mut font = face(cast.mono);
        font.weight = FontWeight(cast.weight);
        let run = TextRun { len: text.len(), font, color: cast.color, background_color: None, underline: None, strikethrough: None };
        let line = self.window.text_system().shape_line(SharedString::from(text.to_string()), self.px(cast.size), &[run], None);
        Words { line, color: cast.color }
    }
}
