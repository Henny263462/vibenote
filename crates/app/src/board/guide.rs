use super::{Board, Drag, Tool};
use crate::theme::Colors;
use gpui::{App, Bounds, Context, Hsla, PathBuilder, Pixels, Point, ScrollEvent, SharedString, TextAlign, Window, fill, outline, point, px, size};
use vibenote_core::ink::guide::{CM, Edge, Guide, Kind, LONG, WIDE, angle, between};
use vibenote_core::ink::{Spot, far};
use vibenote_core::model::Shape;

const OUTSIDE: f32 = 16.;
const INSIDE: f32 = 9.;
const KNOB: f32 = 13.;
const NOTCH: f32 = 56.;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Part {
    Body,
    Knob,
    Close,
}

fn spots(kind: Kind) -> [Spot; 3] {
    match kind {
        Kind::Ruler => [[0., WIDE * 0.7], [LONG / 2. - CM, WIDE * 0.7], [CM - LONG / 2., WIDE * 0.7]],
        Kind::Square => [[0., CM * 1.7], [0., CM * 3.], [0., CM * 6.9]],
    }
}

impl Board {
    pub(super) fn run_guide(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let kind = match id {
            "guide.ruler" => Kind::Ruler,
            "guide.square" => Kind::Square,
            _ => return false,
        };
        let seen = self.seen();
        let middle = [(seen.left + seen.right) / 2., (seen.top + seen.bottom) / 2. - WIDE];
        self.guide = match self.guide.take() {
            Some(old) if old.kind == kind => None,
            Some(old) => Some(Guide::new(kind, old.at)),
            None => Some(Guide::new(kind, middle)),
        };
        cx.notify();
        true
    }

    pub(super) fn has_guide(&self, id: &str) -> bool {
        let kind = self.guide.map(|guide| guide.kind);
        id == "guide.ruler" && kind == Some(Kind::Ruler) || id == "guide.square" && kind == Some(Kind::Square)
    }

    pub(super) fn edge_at(&self, spot: Spot) -> Option<Edge> {
        let z = self.view.zoom;
        let draws = matches!(self.tool, Tool::Pen | Tool::Form(Shape::Line | Shape::Arrow)) || crate::pointer::near() && self.tool == Tool::Point;
        self.guide.filter(|_| draws)?.near(spot, OUTSIDE / z, INSIDE / z)
    }

    pub(super) fn guide_part(&self, at: Point<Pixels>) -> Option<Part> {
        let (guide, spot) = (self.guide?, self.spot(at));
        let [_, knob, close] = spots(guide.kind).map(|own| far(guide.place(own), spot) * self.view.zoom < KNOB + 4.);
        match () {
            _ if knob => Some(Part::Knob),
            _ if close => Some(Part::Close),
            _ if self.edge_at(spot).is_some() => None,
            _ => guide.holds(spot).then_some(Part::Body),
        }
    }

    pub(super) fn press_guide(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(part) = self.guide_part(at) else { return false };
        let spot = self.spot(at);
        match part {
            Part::Close => self.guide = None,
            Part::Knob => self.drag = self.guide.map(|guide| Drag::Spin(angle(guide.at, spot))),
            Part::Body => self.drag = Some(Drag::Slide(spot)),
        }
        cx.notify();
        true
    }

    pub(super) fn slide_guide(&mut self, to: Spot, cx: &mut Context<Self>) {
        let Some(guide) = &mut self.guide else { return };
        match &mut self.drag {
            Some(Drag::Slide(from)) => {
                guide.at = [guide.at[0] + to[0] - from[0], guide.at[1] + to[1] - from[1]];
                *from = to;
            }
            Some(Drag::Spin(from)) => {
                let new = angle(guide.at, to);
                guide.spin(between(*from, new));
                *from = new;
            }
            _ => return,
        }
        cx.notify();
    }

    pub(super) fn twist_guide(&mut self, old: [Point<Pixels>; 2], new: [Point<Pixels>; 2], cx: &mut Context<Self>) {
        let (old, new) = (old.map(|at| self.spot(at)), new.map(|at| self.spot(at)));
        let Some(guide) = &mut self.guide else { return };
        for side in [0, 1] {
            guide.at[side] += (new[0][side] + new[1][side] - old[0][side] - old[1][side]) / 2.;
        }
        let middle = [0, 1].map(|side| (new[0][side] + new[1][side]) / 2.);
        guide.spin_at(between(angle(old[0], old[1]), angle(new[0], new[1])), middle);
        cx.notify();
    }

    pub(super) fn wheel_guide(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) -> bool {
        let spot = self.spot(event.position);
        let over = self.guide.is_some_and(|guide| guide.holds(spot));
        if !over || event.modifiers.control {
            return false;
        }
        let by = event.delta.pixel_delta(px(NOTCH));
        let by = if by.y == px(0.) { by.x } else { by.y };
        if let Some(guide) = &mut self.guide {
            guide.spin_at(by.as_f32() / NOTCH * if event.modifiers.shift { 15. } else { 1. }, spot);
        }
        cx.notify();
        true
    }

    pub(super) fn paint_guide(&self, c: &Colors, window: &mut Window, cx: &mut App) {
        let Some(guide) = self.guide else { return };
        let z = self.view.zoom;
        let put = |spot: Spot| self.dot(guide.place(spot));
        let shape = |mut builder: PathBuilder| {
            let corners = guide.outline();
            builder.move_to(self.dot(corners[0]));
            corners[1..].iter().for_each(|spot| builder.line_to(self.dot(*spot)));
            builder.close();
            builder.build().ok()
        };
        let line: Hsla = c.mid.into();
        if let Some(path) = shape(PathBuilder::fill()) {
            window.paint_path(path, Hsla::from(c.bg).opacity(0.86));
        }
        if let Some(path) = shape(PathBuilder::stroke(px(1.2))) {
            window.paint_path(path, line);
        }
        let mut ticks = PathBuilder::stroke(px(1.));
        let mut tick = |from: Spot, to: Spot| {
            ticks.move_to(put(from));
            ticks.line_to(put(to));
        };
        let (start, count) = match guide.kind {
            Kind::Ruler => (CM / 2. - LONG / 2., 170),
            Kind::Square => (-8. * CM, 160),
        };
        for step in (0..=count).filter(|step| z > 0.55 || step % 5 == 0) {
            let x = start + step as f32 * CM / 10.;
            tick([x, 0.], [x, if step % 10 == 0 { 13. } else { 7. + (step % 5 == 0) as u8 as f32 * 3. }]);
        }
        if guide.kind == Kind::Square {
            tick([0., 0.], [0., CM * 1.2]);
            tick([0., CM * 5.1], [0., CM * 6.4]);
            for step in (1..36).filter(|step| z > 0.4 || step % 3 == 0) {
                let (sin, cos) = (step as f32 * 5.).to_radians().sin_cos();
                let deep = if step % 2 == 0 { 5.1 } else { 5.3 } * CM;
                tick([cos * deep, sin * deep], [cos * 5.5 * CM, sin * 5.5 * CM]);
            }
        }
        if let Ok(path) = ticks.build() {
            window.paint_path(path, line);
        }
        let low = c.low.into();
        for step in 0..=count / 10_i32 {
            let shown = if guide.kind == Kind::Square { (step - 8).abs() } else { step };
            write(&shown.to_string(), 10.5 * z, low, put([start + step as f32 * CM, 23.]), window, cx);
        }
        if guide.kind == Kind::Square && z > 0.5 {
            for step in 2..17 {
                let (sin, cos) = (step as f32 * 10.).to_radians().sin_cos();
                write(&(step * 10).to_string(), 9. * z, low, put([cos * 4.72 * CM, sin * 4.72 * CM]), window, cx);
            }
        }
        let [text, knob, close] = spots(guide.kind).map(put);
        write(&format!("{}°", guide.degrees()), 15. * z.max(0.7), c.text.into(), text, window, cx);
        let on = self.guide_part(self.mouse).filter(|_| self.inside);
        for (at, name, part) in [(knob, "turn", Part::Knob), (close, "x", Part::Close)] {
            let area = Bounds::centered_at(at, size(px(KNOB * 2.), px(KNOB * 2.)));
            window.paint_quad(fill(area, if on == Some(part) { c.hover } else { c.panel }).corner_radii(px(KNOB)));
            window.paint_quad(outline(area, c.line, gpui::BorderStyle::Solid).corner_radii(px(KNOB)));
            let mark = Bounds::centered_at(at, size(px(14.), px(14.)));
            let path = SharedString::from(format!("icons/{name}.svg"));
            let _ = window.paint_svg(mark, path, None, gpui::TransformationMatrix::unit(), c.mid.into(), cx);
        }
        self.paint_length(c, window, cx);
    }

    fn paint_length(&self, c: &Colors, window: &mut Window, cx: &mut App) {
        let Some(Drag::Draw(draw)) = self.drag.as_ref().filter(|drag| matches!(drag, Drag::Draw(draw) if draw.edge.is_some())) else { return };
        let (Some(first), Some(last)) = (draw.stroke.points.first(), draw.stroke.points.last()) else { return };
        let long = far([first[0], first[1]], [last[0], last[1]]) / CM;
        let text = format!("{} cm", vibenote_core::calc::show((long as f64 * 10.).round() / 10., vibenote_lang::code() == "de"));
        let at = self.mouse - point(px(0.), px(34.));
        let area = Bounds::centered_at(at, size(px(68.), px(26.)));
        window.paint_quad(fill(area, c.text).corner_radii(px(7.)));
        write(&text, 13., c.panel.into(), at, window, cx);
    }
}

fn write(text: &str, letters: f32, color: Hsla, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let words = crate::canvas::label(window, text, px(letters), 500., color);
    let high = px(letters * 1.4);
    let _ = words.line.paint(at - point(words.width() / 2., high / 2.), high, TextAlign::Left, None, window, cx);
}
