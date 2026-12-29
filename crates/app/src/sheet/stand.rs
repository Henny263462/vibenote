use super::shape::{Cast, Mode, Press, face};
use super::{Desk, Shaped, Sheet};
use crate::theme::Colors;
use gpui::{Bounds, FontWeight, Hsla, Pixels, Point, TextRun, point, size};
use std::ops::Range;
use vibenote_core::cards;
use vibenote_core::tasks::{Date, Sign, bell_label, day_label, every_label, signs};

pub const HIGHS: [&str; 5] = ["Lowest", "Low", "Medium", "High", "Highest"];

pub enum Stand {
    Joint(bool),
    Sign(Sign, Date),
}

pub struct Badge {
    pub shown: Range<usize>,
    pub src: usize,
    pub icon: &'static str,
    pub color: Hsla,
}

pub fn high_color(high: i8, c: &Colors) -> Hsla {
    match high {
        2.. => c.danger.into(),
        1 => c.accent.into(),
        _ => c.info.into(),
    }
}

pub fn stands(text: &str, cast: Cast, mode: Mode) -> Vec<(Range<usize>, Stand)> {
    if cast.signs && mode != Mode::Raw && !text.is_ascii() {
        let today = vibenote_core::now().date();
        return signs(text).into_iter().map(|(range, sign)| (range, Stand::Sign(sign, today))).collect();
    }
    let joint = if cast.joint && mode == Mode::Hide { cards::joint(text) } else { None };
    joint.into_iter().map(|(range, both)| (range, Stand::Joint(both))).collect()
}

pub fn stamp_of(sign: Sign, today: Date, c: &Colors) -> (&'static str, String, Hsla) {
    let (mid, danger, accent): (Hsla, Hsla, Hsla) = (c.mid.into(), c.danger.into(), c.accent.into());
    let near = |day: Date| {
        if day < today {
            danger
        } else if day == today {
            accent
        } else {
            mid
        }
    };
    match sign {
        Sign::Due(day) => ("calendar", day_label(day, today), near(day)),
        Sign::Bell(when) => ("bell", bell_label(when, today), mid),
        Sign::Clock(time) => ("bell", time.strftime("%H:%M").to_string(), mid),
        Sign::Every(every) => ("sync", every_label(every), mid),
        Sign::High(high) => ("flag", String::new(), high_color(high, c)),
        Sign::Done(day) => ("check", day_label(day, today), c.low.into()),
    }
}

impl Desk<'_> {
    pub(super) fn stand(&self, press: &mut Press, text: &str, (range, stand): (Range<usize>, &Stand), due: Option<Date>, cast: Cast, run: TextRun) {
        let c = &self.colors;
        match stand {
            Stand::Joint(both) => {
                let pad = |on: bool| if on { "" } else { " " };
                let sign = if *both { "↔" } else { "→" };
                let sign = format!("{}{sign}{}", pad(text[..range.start].ends_with(' ')), pad(text[range.end..].starts_with(' ')));
                press.add(range, &sign, true, TextRun { color: c.accent.into(), ..run });
            }
            Stand::Sign(sign, today) => {
                let (icon, mut label, mut color) = stamp_of(*sign, *today, c);
                if let Sign::Bell(when) = sign
                    && due == Some(when.date())
                {
                    label = when.strftime("%H:%M").to_string();
                }
                if cast.struck {
                    color = c.low.into();
                }
                let letters = self.px(cast.size);
                let mut font = face(false);
                font.weight = FontWeight(500.);
                let space = self.window.text_system().layout_width(self.window.text_system().resolve_font(&font), letters, '\u{a0}');
                let room = "\u{a0}".repeat((letters * 1.25 / space).ceil().max(1.) as usize);
                let front = press.text.len();
                let label = if label.is_empty() { room.clone() } else { format!("{room}{}\u{a0}", label.replace(' ', "\u{a0}")) };
                let back = Hsla { a: if c.dark { 0.16 } else { 0.12 }, ..color };
                let run = TextRun { font, color, background_color: Some(back), underline: None, strikethrough: None, ..run };
                press.badges.push(Badge { shown: front..front + label.len(), src: range.start, icon, color });
                press.add(range, &label, true, run);
            }
        }
    }
}

impl Shaped {
    pub(super) fn badge(&self, badge: &Badge) -> Bounds<Pixels> {
        let side = self.line.ascent() * 0.95;
        let spot = self.spot(badge.shown.start) + point(side * 0.18, (self.high - side) / 2.);
        Bounds::new(spot, size(side, side))
    }
}

impl Sheet {
    pub fn stamp(&self, spot: Point<Pixels>) -> Option<usize> {
        let chunk = self.chunks.iter().find(|chunk| chunk.area.contains(&spot))?;
        let text = chunk.text.as_ref()?;
        let shown = text.index(spot - chunk.area.origin)?;
        text.badges.iter().find(|badge| badge.shown.contains(&shown)).map(|badge| chunk.src.start + badge.src)
    }
}
