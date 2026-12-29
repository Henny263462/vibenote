use super::Deco;
use super::lay::Lay;
use crate::canvas::{Canvas, label};
use crate::deck::{State, clock};
use crate::theme::Colors;
use gpui::{Bounds, Corners, Hsla, Pixels, Point, point, px, size};
use vibenote_lang::t;

const HIGH: f32 = 64.;
const WIDE: f32 = 440.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Main,
    Side,
    Seek(f32),
}

struct Parts {
    main: Bounds<Pixels>,
    side: Bounds<Pixels>,
    bar: Bounds<Pixels>,
}

fn parts(area: Bounds<Pixels>, z: f32) -> Parts {
    let px = |value: f32| px(value * z);
    let main = Bounds::new(point(area.left() + px(12.), area.top() + px(13.)), size(px(38.), px(38.)));
    let side = Bounds::new(point(area.right() - px(58.), area.top() + px(8.)), size(px(48.), px(24.)));
    let left = main.right() + px(14.);
    let bar = Bounds::new(point(left, area.top() + px(43.)), size((area.right() - px(108.) - left).max(px(20.)), px(4.)));
    Parts { main, side, bar }
}

pub fn share(area: Bounds<Pixels>, at: Point<Pixels>, z: f32) -> f32 {
    let bar = parts(area, z).bar;
    ((at.x - bar.left()) / bar.size.width).clamp(0., 1.)
}

pub fn key_at(area: Bounds<Pixels>, at: Point<Pixels>, z: f32, state: State) -> Option<Key> {
    let parts = parts(area, z);
    let taped = matches!(state, State::Taped { .. });
    match () {
        _ if parts.main.contains(&at) => Some(Key::Main),
        _ if parts.side.contains(&at) && matches!(state, State::Taped { .. } | State::Loaded { .. }) => Some(Key::Side),
        _ if !taped && parts.bar.dilate(px(9. * z)).contains(&at) => Some(Key::Seek(share(area, at, z))),
        _ => None,
    }
}

pub struct Card<'a> {
    pub name: &'a str,
    pub state: State,
    pub marks: &'a [f32],
    pub mouse: Option<Point<Pixels>>,
    pub scale: f32,
}

impl Card<'_> {
    pub fn paint(&self, area: Bounds<Pixels>, c: &Colors, to: &mut dyn Canvas) {
        let z = self.scale;
        let (parts, size_of) = (parts(area, z), |value: f32| px(value * z));
        let on = self.mouse.and_then(|mouse| key_at(area, mouse, z, self.state));
        let taped = matches!(self.state, State::Taped { .. });
        to.fill(area, c.panel.into(), Corners::all(size_of(10.)));
        to.frame(area, if taped { c.danger } else { c.line }.into(), Corners::all(size_of(10.)));
        let face: Hsla = if taped { c.danger } else { c.main }.into();
        to.fill(parts.main, if on == Some(Key::Main) { face.opacity(0.85) } else { face }, Corners::all(parts.main.size.width / 2.));
        let (symbol, at, long) = match self.state {
            State::Taped { at, .. } => ("stop", at, None),
            State::Loaded { at, long, on, .. } => (if on { "pause" } else { "play" }, at, Some(long)),
            State::Waiting => ("more", 0., None),
            State::Still(long) => ("play", 0., long),
        };
        let mark = Bounds::centered_at(parts.main.center(), size(size_of(17.), size_of(17.)));
        to.icon(symbol, mark, if taped { gpui::white() } else { c.on_main });
        let write = |text: &str, letters: f32, weight: f32, color: Hsla, at: Point<Pixels>, room: Option<Pixels>, to: &mut dyn Canvas| {
            let mut line = label(to.window(), text, size_of(letters), weight, color);
            if let Some(room) = room.filter(|room| line.width() > *room) {
                let end = line.closest_index_for_x((room - size_of(10.)).max(px(0.)));
                line = label(to.window(), &format!("{}…", &text[..end]), size_of(letters), weight, color);
            }
            let left = if room.is_none() { line.width() } else { px(0.) };
            to.words(&line, point(at.x - left, at.y), size_of(20.));
        };
        let title = self.name.rsplit('/').next().unwrap_or(self.name);
        let title = title.rsplit_once('.').map_or(title, |(stem, _)| stem);
        let spot = point(parts.bar.left(), area.top() + size_of(11.));
        write(title, 14., 550., c.text.into(), spot, Some(parts.side.left() - parts.bar.left()), to);
        let time = long.map_or_else(|| clock(at), |long| format!("{} / {}", clock(at), clock(long)));
        let time = if self.state == State::Still(None) { String::new() } else { time };
        write(&time, 12., 400., c.mid.into(), point(area.right() - size_of(13.), area.top() + size_of(35.)), None, to);
        let round = Corners::all(size_of(2.));
        to.fill(parts.bar, c.line.into(), round);
        let share = match self.state {
            State::Taped { level, .. } => level.sqrt(),
            _ => long.map_or(0., |long| (at / long.max(0.01)).clamp(0., 1.)),
        };
        to.fill(Bounds::new(parts.bar.origin, size(parts.bar.size.width * share, parts.bar.size.height)), face, round);
        if let Some(long) = long {
            for mark in self.marks.iter().filter(|mark| **mark <= long) {
                let x = parts.bar.left() + parts.bar.size.width * (mark / long.max(0.01));
                let dot = Bounds::new(point(x, parts.bar.bottom() + size_of(3.)), size(size_of(2.), size_of(4.)));
                to.fill(dot, c.track.into(), Corners::default());
            }
        }
        if matches!(self.state, State::Loaded { .. }) || matches!(on, Some(Key::Seek(_))) {
            let knob = point(parts.bar.left() + parts.bar.size.width * share, parts.bar.center().y);
            to.fill(Bounds::centered_at(knob, size(size_of(12.), size_of(12.))), face, Corners::all(size_of(6.)));
        }
        if on == Some(Key::Side) {
            to.fill(parts.side, c.hover.into(), Corners::all(size_of(6.)));
        }
        let middle = |wide: f32| Bounds::centered_at(parts.side.center(), size(size_of(wide), size_of(wide)));
        match self.state {
            State::Taped { on, .. } => to.icon(if on { "pause" } else { "mic" }, middle(16.), c.mid.into()),
            State::Loaded { pace, .. } => {
                let text = format!("{}×", vibenote_core::calc::show(pace as f64, vibenote_lang::code() == "de"));
                write(&text, 12.5, 550., c.mid.into(), point(parts.side.right() - size_of(9.), parts.side.top() + size_of(2.)), None, to);
            }
            _ => {}
        }
        if matches!(self.state, State::Taped { on: false, .. }) {
            let spot = point(parts.bar.right(), area.top() + size_of(11.));
            write(t("Paused"), 12., 400., c.danger.into(), spot, None, to);
        }
    }
}

impl Lay<'_, '_> {
    pub(super) fn sound(&mut self, name: &str, left: Pixels) {
        let wide = self.desk.px(WIDE).min(self.width - left);
        let area = Bounds::new(point(left, self.y + self.desk.px(4.)), size(wide, self.desk.px(HIGH)));
        self.decos.push(Deco::Sound { area, name: name.into() });
        self.y = area.bottom() + self.desk.px(4.);
    }
}
