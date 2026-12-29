use super::{Deco, Shaped, Sheet};
use crate::canvas::{Canvas, check, thin};
use crate::chart::Figure;
use crate::theme::Colors;
use gpui::{Bounds, Corners, Hsla, Pixels, Point, point, px, size};

pub enum Alive<'a> {
    Chart(&'a Figure),
    Sound(&'a str),
}

impl Alive<'_> {
    pub fn still(self, area: Bounds<Pixels>, c: &Colors, to: &mut dyn Canvas) {
        match self {
            Self::Chart(figure) => {
                let mut live = crate::chart::Live::default();
                live.stage = true;
                figure.paint(area, &mut live, None, 1., c, to);
            }
            Self::Sound(name) => {
                super::Card { name, state: crate::deck::State::Still(None), marks: &[], mouse: None, scale: 1. }.paint(area, c, to);
            }
        }
    }
}

pub type Drawn<'a> = dyn FnMut(Alive, Bounds<Pixels>, &mut dyn Canvas) + 'a;

impl Sheet {
    pub fn paint(
        &self,
        origin: Point<Pixels>,
        clip: Bounds<Pixels>,
        marks: &[(Bounds<Pixels>, Hsla)],
        c: &Colors,
        to: &mut dyn Canvas,
        alive: &mut Drawn,
    ) {
        let seen = |area: Bounds<Pixels>| area.origin.y + origin.y < clip.bottom() && area.bottom() + origin.y > clip.top();
        for deco in self.decos.iter().filter(|deco| seen(deco.area())) {
            let area = deco.area() + origin;
            match deco {
                Deco::Fill { color, round, .. } => to.fill(area, *color, Corners::all(*round)),
                Deco::Frame { color, round, .. } => to.frame(area, *color, Corners::all(*round)),
                Deco::Label { line, at, high } => to.words(line, *at + origin, *high),
                Deco::Check { state, .. } => check(area, *state, c, to),
                Deco::Picture { image, .. } => to.image(area, image, px(4.)),
                Deco::Icon { name, color, .. } => to.icon(name, area, *color),
                Deco::Chart { figure, .. } => alive(Alive::Chart(figure), area, to),
                Deco::Sound { name, .. } => alive(Alive::Sound(name), area, to),
                Deco::Hot { .. } => {}
            }
        }
        for (area, color) in marks.iter().filter(|(area, _)| seen(*area)) {
            to.fill(*area + origin, *color, Corners::default());
        }
        for chunk in self.chunks.iter().filter(|chunk| seen(chunk.area)) {
            if let Some(text) = &chunk.text {
                text.paint(chunk.area.origin + origin, to);
            }
        }
    }
}

impl Shaped {
    pub fn base(&self) -> Pixels {
        (self.high - self.line.ascent() - self.line.descent()) / 2. + self.line.ascent()
    }

    fn paint(&self, at: Point<Pixels>, to: &mut dyn Canvas) {
        for (range, color) in &self.chips {
            for area in self.bars(range.clone(), px(0.)) {
                let edge = (area.size.height * 0.09).round();
                let area = Bounds::new(at + area.origin + point(-edge, edge), area.size + size(edge * 2., -edge * 2.));
                to.fill(area, *color, Corners::all(edge * 2.));
            }
        }
        to.text(self, at);
        for rule in &self.rules {
            for area in self.bars(rule.range.clone(), px(0.)) {
                let down = if rule.struck { self.base() - self.line.ascent() * 0.3 } else { self.base() + self.line.descent() * 0.6 };
                to.fill(thin(at + area.origin + point(px(0.), down), area.size.width), rule.color, Corners::default());
            }
        }
        for badge in &self.badges {
            let area = self.badge(badge);
            to.icon(badge.icon, Bounds::new(at + area.origin, area.size), badge.color);
        }
        for (shown, image, area, drop) in &self.formulas {
            let spot = self.spot(*shown) + point(px(0.), self.base() - area.height + *drop);
            to.image(Bounds::new(at + spot, *area), image, px(0.));
        }
    }
}
