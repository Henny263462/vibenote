use super::{Board, Drag, Said, Tool};
use crate::pointer::{Phase, Sample};
use crate::strips::Mode;
use gpui::Context;
use std::sync::Arc;
use std::time::Duration;
use vibenote_core::ink::guide::Edge;
use vibenote_core::ink::{Spot, far, guess, rub, shape, touches};
use vibenote_core::model::{Nib, Shape, Stroke};

pub struct Draw {
    pub stroke: Stroke,
    pub form: Option<(Shape, Spot)>,
    still: Spot,
    fixed: bool,
    flat: bool,
    pub edge: Option<Edge>,
}

impl Board {
    pub(super) fn begin_draw(&mut self, spot: Spot, press: f32, form: Option<Shape>, cx: &mut Context<Self>) {
        if self.is_barred(cx) {
            return self.refuse(cx);
        }
        self.finish(cx);
        self.picked.clear();
        let quill = self.book.read(cx).saved.clone();
        let quill = quill.quills.get(quill.quill).cloned().unwrap_or_default();
        let flat = !quill.press;
        let press = if flat { 0.5 } else { press };
        let width = if form.is_some() { quill.width.min(6.) } else { quill.width };
        let edge = self.edge_at(spot);
        let spot = edge.map_or(spot, |edge| edge.put(spot, width / 2.));
        let form = form.or(edge.map(|_| Shape::Line));
        let stroke = Stroke {
            id: vibenote_core::ids::fresh(),
            tool: if form.is_some() && edge.is_none() { Nib::Pen } else { quill.nib },
            color: quill.color,
            width,
            shape: form,
            points: vec![[spot[0], spot[1], press]],
            ..Stroke::default()
        };
        self.drag = Some(Drag::Draw(Draw { stroke, form: form.map(|form| (form, spot)), still: spot, fixed: false, flat, edge }));
        cx.notify();
    }

    pub(super) fn draw_to(&mut self, spot: Spot, press: f32, even: bool, cx: &mut Context<Self>) {
        let z = self.view.zoom;
        let Some(Drag::Draw(draw)) = &mut self.drag else { return };
        if draw.fixed {
            return;
        }
        if let Some((kind, from)) = draw.form {
            let to = draw.edge.map_or(spot, |edge| edge.put(spot, draw.stroke.width / 2.));
            draw.stroke.points = shape(kind, from, to, even && draw.edge.is_none());
            cx.notify();
            return;
        }
        let last = draw.stroke.points.last().map_or(spot, |last| [last[0], last[1]]);
        if far(last, spot) * z < 0.7 {
            return;
        }
        draw.stroke.points.push([spot[0], spot[1], if draw.flat { 0.5 } else { press }]);
        if far(draw.still, spot) * z > 5. {
            draw.still = spot;
            self.wait_still(cx);
        }
        cx.notify();
    }

    pub fn pen(&mut self, sample: Sample, cx: &mut Context<Self>) {
        if self.show.is_some() {
            return self.show_pen(sample, cx);
        }
        let spot = self.inside(self.spot(sample.at));
        self.mouse = sample.at;
        match sample.phase {
            Phase::Down => {
                cx.emit(Said::Here);
                self.pop = None;
                let inside = self.picked_frame().is_some_and(|frame| frame.holds(spot));
                if !sample.eraser && self.press_guide(sample.at, cx) {
                    return;
                }
                match self.tool {
                    _ if sample.eraser => self.begin_rub(spot, cx),
                    Tool::Rub => self.begin_rub(spot, cx),
                    Tool::Point | Tool::Lasso if inside => self.begin_change(super::handles::How::Move, spot, cx),
                    Tool::Lasso => self.drag = Some(Drag::Lasso(vec![spot])),
                    _ if sample.barrel => self.drag = Some(Drag::Lasso(vec![spot])),
                    Tool::Form(form) => self.begin_draw(spot, sample.press, Some(form), cx),
                    _ => self.begin_draw(spot, sample.press, None, cx),
                }
            }
            Phase::Move => match &mut self.drag {
                Some(Drag::Draw(_)) => self.draw_to(spot, sample.press, false, cx),
                Some(Drag::Rub { .. }) => self.rub_to(spot, cx),
                Some(Drag::Slide(_) | Drag::Spin(_)) => self.slide_guide(spot, cx),
                Some(Drag::Change(_)) => self.change_to(spot, false, cx),
                Some(Drag::Lasso(spots)) => spots.push(spot),
                _ => {}
            },
            Phase::Up => self.release(spot, cx),
        }
        cx.notify();
    }

    fn wait_still(&mut self, cx: &mut Context<Self>) {
        self.holding = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            let _ = this.update(cx, |board, cx| {
                let Some(Drag::Draw(draw)) = &mut board.drag else { return };
                if let Some((kind, points)) = guess(&draw.stroke.points) {
                    (draw.stroke.shape, draw.stroke.points, draw.fixed) = (Some(kind), points, true);
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn end_draw(&mut self, draw: Draw, cx: &mut Context<Self>) {
        self.holding = None;
        let mut stroke = draw.stroke;
        if draw.form.is_some() && stroke.points.len() < 2 {
            return;
        }
        stroke.points.iter_mut().for_each(|point| *point = [round(point[0]), round(point[1]), (point[2] * 1000.).round() / 1000.]);
        self.keep_past(false);
        self.note_drawn(&stroke.id, cx);
        Arc::make_mut(&mut self.page.strokes).push(Arc::new(stroke));
        self.touch(cx);
    }

    pub(super) fn rub_reach(&self) -> f32 {
        10. / self.view.zoom.max(0.3)
    }

    pub(super) fn begin_rub(&mut self, spot: Spot, cx: &mut Context<Self>) {
        if self.is_barred(cx) {
            return self.refuse(cx);
        }
        self.finish(cx);
        self.picked.clear();
        self.keep_past(false);
        self.drag = Some(Drag::Rub { at: spot, hit: false });
        self.rub_to(spot, cx);
    }

    pub(super) fn rub_to(&mut self, to: Spot, cx: &mut Context<Self>) {
        let Some(Drag::Rub { at, hit }) = &self.drag else { return };
        let (from, mut hit, reach) = (*at, *hit, self.rub_reach());
        let parts = self.book.read(cx).saved.rub_parts;
        let steps = (far(from, to) / (reach * 0.7)).ceil().max(1.) as usize;
        for step in 1..=steps {
            let share = step as f32 / steps as f32;
            let spot = [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share];
            hit |= self.rub_at(spot, reach, parts);
        }
        self.drag = Some(Drag::Rub { at: to, hit });
        cx.notify();
    }

    fn rub_at(&mut self, spot: Spot, reach: f32, parts: bool) -> bool {
        let mut inks = std::mem::take(&mut self.inks);
        let touched: Vec<usize> = (0..self.page.strokes.len())
            .filter(|index| {
                let stroke = &self.page.strokes[*index];
                inks.frame(stroke).grow(reach).holds(spot) && touches(stroke, spot, reach)
            })
            .collect();
        self.inks = inks;
        if touched.is_empty() {
            return false;
        }
        let strokes = Arc::make_mut(&mut self.page.strokes);
        for index in touched.into_iter().rev() {
            let rest = if parts { rub(&strokes[index], spot, reach).unwrap_or_default() } else { Vec::new() };
            strokes.splice(index..index + 1, rest.into_iter().map(Arc::new));
        }
        true
    }

    pub fn choose(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.tool = tool;
        self.pop = None;
        if !matches!(tool, Tool::Point | Tool::Hand) {
            self.mode = Mode::Draw;
        }
        self.over = super::hover::Over::Nothing;
        if tool != Tool::Point {
            self.finish(cx);
            if tool != Tool::Lasso {
                self.picked.clear();
            }
        }
        cx.notify();
    }
}

fn round(value: f32) -> f32 {
    vibenote_core::ink::round(value)
}
