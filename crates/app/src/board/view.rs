use super::{Board, Place};
use gpui::{Context, Pixels, Point, ScrollEvent, point, px};
use vibenote_core::ink::{Frame, Spot, frame};
use vibenote_core::model::{Item, Kind};
use vibenote_core::page::DOC_WIDTH;

pub const LEFT: f32 = 56.;
pub const TOP: f32 = 128.;
const GAP: f32 = 24.;
const SPARE: f32 = 120.;
const LEAST: f32 = 0.1;
const SLIM: f32 = 120.;
const MOST: f32 = 6.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub at: Spot,
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { at: [-LEFT, -TOP], zoom: 1. }
    }
}

fn keep(at: Spot, content: &Frame, [wide, high]: Spot, simple: bool) -> Spot {
    let least = [(content.left - GAP).min(-LEFT), (content.top - GAP).min(-TOP)];
    let fits = content.right + if simple { GAP } else { SPARE } <= wide - LEFT;
    let right = if fits { -LEFT } else { content.right - wide * 0.75 };
    let most = [right.max(-LEFT), (content.bottom - high * 0.4).max(-TOP)];
    [0, 1].map(|axis| at[axis].clamp(least[axis], most[axis]))
}

pub(super) fn stop(frame: &Frame, by: Spot) -> Spot {
    [by[0].max((GAP - LEFT - frame.left).min(0.)), by[1].max((GAP - TOP - frame.top).min(0.))]
}

impl Board {
    pub fn spot(&self, at: Point<Pixels>) -> Spot {
        let at = at - self.area.origin;
        [at.x.as_f32() / self.view.zoom + self.view.at[0], at.y.as_f32() / self.view.zoom + self.view.at[1]]
    }

    pub fn dot(&self, spot: Spot) -> Point<Pixels> {
        let z = self.view.zoom;
        self.area.origin + point(px((spot[0] - self.view.at[0]) * z), px((spot[1] - self.view.at[1]) * z))
    }

    pub fn seen(&self) -> Frame {
        let z = self.view.zoom;
        Frame::new(self.view.at[0], self.view.at[1], self.area.size.width.as_f32() / z, self.area.size.height.as_f32() / z)
    }

    pub fn column(&self) -> f32 {
        match () {
            _ if !self.page.is_simple() => DOC_WIDTH,
            _ if self.show.is_some() => super::show::COLUMN,
            _ => DOC_WIDTH.min(self.room()),
        }
    }

    fn room(&self) -> f32 {
        (self.area.size.width.as_f32() / self.view.zoom - LEFT - GAP).max(200.)
    }

    pub fn limit(&self, item: &Item) -> f32 {
        let own = self.page.limit(item);
        match () {
            _ if !self.page.is_simple() => own,
            _ if self.show.is_some() => own.min(super::show::COLUMN),
            _ => own.min(self.room()),
        }
    }

    pub fn width(&self, item: &Item) -> f32 {
        match item.kind {
            Kind::Text if item.w.is_some() => self.limit(item),
            Kind::Text => {
                let limit = self.limit(item);
                self.sheets.get(&item.id).map_or(limit, |laid| laid.wide.max(SLIM).min(limit))
            }
            Kind::File => item.w.unwrap_or(280.),
            _ => item.w.unwrap_or(400.),
        }
    }

    pub fn frame_of(&self, item: &Item) -> Frame {
        let wide = self.width(item);
        let high = match item.kind {
            Kind::Text => self.sheets.get(&item.id).map_or(24., |laid| laid.high),
            Kind::File => item.h.unwrap_or(56.),
            _ => item.h.unwrap_or(wide * 0.75),
        };
        Frame::new(item.x, item.y, wide, high)
    }

    pub fn content(&self) -> Frame {
        let base = if self.is_doc() { Frame::new(0., -84., self.column(), 84.) } else { Frame::new(0., -84., 300., 84.) };
        let items = self.page.layout.items.iter().filter(|item| item.kind != Kind::Ink).map(|item| self.frame_of(item));
        self.page.strokes.iter().map(|stroke| frame(stroke)).chain(items).fold(base, Frame::join)
    }

    pub fn hold(&mut self) {
        let (content, seen) = (self.content(), self.seen());
        self.view.at = keep(self.view.at, &content, [seen.wide(), seen.high()], self.page.is_simple());
    }

    pub(super) fn inside(&self, spot: Spot) -> Spot {
        [spot[0].max(self.view.at[0].min(-LEFT)), spot[1].max(self.view.at[1].min(-TOP))]
    }

    pub fn scroll(&mut self, by: Point<Pixels>, cx: &mut Context<Self>) {
        let z = self.view.zoom;
        let old = self.view;
        self.view.at = [self.view.at[0] - by.x.as_f32() / z, self.view.at[1] - by.y.as_f32() / z];
        self.hold();
        if old != self.view {
            cx.notify();
        }
    }

    pub fn zoom_to(&mut self, zoom: f32, around: Point<Pixels>, cx: &mut Context<Self>) {
        let keep = self.spot(around);
        self.view.zoom = zoom.clamp(LEAST, MOST);
        let now = self.spot(around);
        self.view.at = [self.view.at[0] + keep[0] - now[0], self.view.at[1] + keep[1] - now[1]];
        self.hold();
        cx.notify();
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        let content = self.content().grow(40.).join(Frame::new(-LEFT, -TOP, LEFT, TOP));
        let (wide, high) = (self.area.size.width.as_f32(), self.area.size.height.as_f32());
        self.view.zoom = (wide / content.wide()).min(high / content.high()).clamp(LEAST, 1.5);
        self.view.at = [content.left, content.top];
        self.hold();
        cx.notify();
    }

    pub(super) fn show_spot(&mut self, spot: Spot) {
        let seen = self.seen();
        if spot[1] < seen.top || spot[1] > seen.bottom - seen.high() * 0.4 {
            self.view.at[1] = spot[1] - seen.high() * 0.15;
        }
        if spot[0] < seen.left || spot[0] > seen.right - seen.wide() * 0.2 {
            self.view.at[0] = spot[0] - seen.wide() * 0.1;
        }
        self.hold();
    }

    pub(super) fn show_caret(&mut self) {
        let Some(caret) = self.caret() else { return };
        let (area, z) = (self.area, self.view.zoom);
        let edge = px(48.).min(area.size.height / 4.);
        let (up, down) = (caret.top() - area.top() - edge, caret.bottom() - area.bottom() + edge * 1.6);
        if up < px(0.) {
            self.view.at[1] += up.as_f32() / z;
        } else if down > px(0.) {
            self.view.at[1] += down.as_f32() / z;
        }
        let (left, right) = (caret.left() - area.left() - px(24.), caret.right() - area.right() + px(24.));
        if left < px(0.) {
            self.view.at[0] += left.as_f32() / z;
        } else if right > px(0.) {
            self.view.at[0] += right.as_f32() / z;
        }
    }

    pub fn go_to(&mut self, src: &str, offset: usize, cx: &mut Context<Self>) {
        let Some(id) = self.page.layout.items.iter().find(|item| item.src == src && item.kind == Kind::Text).map(|item| item.id.clone()) else {
            return;
        };
        self.start(Place::Item(id.clone()), offset, cx);
        self.aim = Some((id, offset));
        cx.notify();
    }

    pub(super) fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let mut by = event.delta.pixel_delta(px(56.));
        if self.show.is_some() {
            return self.show_wheel(by.y.as_f32(), cx);
        }
        if self.wheel_guide(event, cx) {
            return;
        }
        if event.modifiers.control {
            return self.zoom_to(self.view.zoom * (by.y.as_f32() * 0.0022).exp(), event.position, cx);
        }
        if event.modifiers.shift && by.x == px(0.) {
            by = point(by.y, px(0.));
        }
        self.scroll(by, cx);
        self.mouse = event.position;
    }
}

#[cfg(test)]
mod tests {
    use super::{LEFT, TOP, keep, stop};
    use vibenote_core::ink::Frame;

    #[test]
    fn title_stays_in_its_corner() {
        let page = Frame::new(-4., -84., 870., 700.);
        for at in [[-900., -900.], [300., -TOP], [-LEFT, -TOP]] {
            assert_eq!(keep(at, &page, [1140., 800.], false), [-LEFT, -TOP]);
        }
        assert_eq!(keep([500., 0.], &page, [800., 800.], false), [266., 0.]);
    }

    #[test]
    fn things_left_of_the_corner_stay_in_reach() {
        let page = Frame::new(-300., -84., 1000., 700.);
        assert_eq!(keep([-900., -TOP], &page, [1140., 800.], false)[0], -324.);
        assert_eq!(keep([-LEFT, -TOP], &page, [1140., 800.], false)[0], -LEFT);
    }

    #[test]
    fn nothing_moves_out_of_the_corner() {
        assert_eq!(stop(&Frame::new(0., 0., 100., 100.), [-500., -20.]), [-32., -20.]);
        assert_eq!(stop(&Frame::new(-300., 0., 100., 100.), [-50., 0.]), [0., 0.]);
    }
}
