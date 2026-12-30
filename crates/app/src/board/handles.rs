use super::view::stop;
use super::{Board, Drag};
use crate::theme::Colors;
use gpui::{Bounds, Context, Pixels, Point, Window, fill, outline, point, px, size};
use std::collections::HashSet;
use std::sync::Arc;
use vibenote_core::ink::{Frame, Spot, change, round};
use vibenote_core::model::{Item, Kind, Stroke};

#[derive(Clone, Copy, PartialEq)]
pub enum How {
    Move,
    Scale(usize),
    Turn,
}

pub struct Change {
    pub how: How,
    pub from: Spot,
    pub frame: Frame,
    pub items: Vec<Item>,
    pub base: Vec<Arc<Stroke>>,
    pub strokes: Vec<Stroke>,
    pub hidden: HashSet<String>,
    pub began: bool,
}

pub fn near(handle: Point<Pixels>, at: Point<Pixels>) -> bool {
    let gap = handle - at;
    gap.x.abs() < px(9.) && gap.y.abs() < px(9.)
}

impl Board {
    pub fn picked_frame(&self) -> Option<Frame> {
        if self.picked.is_empty() {
            return None;
        }
        if let Some(Drag::Change(change)) = &self.drag {
            let moved = change.strokes.iter().map(vibenote_core::ink::frame);
            return Some(self.item_frames().chain(moved).fold(Frame::NONE, Frame::join));
        }
        let strokes =
            self.page.strokes.iter().filter(|stroke| self.picked.strokes.contains(&stroke.id)).map(|stroke| vibenote_core::ink::frame(stroke));
        Some(self.item_frames().chain(strokes).fold(Frame::NONE, Frame::join)).filter(|frame| !frame.is_empty())
    }

    fn item_frames(&self) -> impl Iterator<Item = Frame> + '_ {
        self.page.layout.items.iter().filter(|item| self.picked.items.contains(&item.id)).map(|item| self.frame_of(item))
    }

    pub(super) fn corners(&self, frame: &Frame) -> [Point<Pixels>; 4] {
        let area = self.screen(frame).dilate(px(6.));
        [area.origin, area.top_right(), area.bottom_right(), area.bottom_left()]
    }

    pub(super) fn turner(&self, frame: &Frame) -> Point<Pixels> {
        let area = self.screen(frame).dilate(px(6.));
        point(area.center().x, area.top() - px(24.))
    }

    pub(super) fn paint_picked(&self, c: &Colors, window: &mut Window) {
        let Some(frame) = self.picked_frame() else { return };
        let area = self.screen(&frame).dilate(px(6.));
        window.paint_quad(outline(area, c.main, gpui::BorderStyle::Dashed).corner_radii(px(4.)));
        let knob = |at: Point<Pixels>, round: Pixels, window: &mut Window| {
            let area = Bounds::centered_at(at, size(px(10.), px(10.)));
            window.paint_quad(fill(area, gpui::white()).corner_radii(round));
            window.paint_quad(outline(area, c.main, gpui::BorderStyle::Solid).corner_radii(round));
        };
        for corner in self.corners(&frame) {
            knob(corner, px(3.), window);
        }
        if self.picked.items.is_empty() {
            knob(self.turner(&frame), px(5.), window);
        }
    }

    pub(super) fn moving_strokes(&self) -> Option<&HashSet<String>> {
        match &self.drag {
            Some(Drag::Change(change)) => Some(&change.hidden),
            _ => None,
        }
    }

    pub(super) fn begin_change(&mut self, how: How, from: Spot, cx: &mut Context<Self>) {
        let Some(frame) = self.picked_frame().filter(|_| !self.is_barred(cx)) else { return };
        self.finish(cx);
        let items = self.page.layout.items.iter().filter(|item| self.picked.items.contains(&item.id)).cloned().collect();
        let base: Vec<Arc<Stroke>> = self.page.strokes.iter().filter(|stroke| self.picked.strokes.contains(&stroke.id)).cloned().collect();
        let strokes = base.iter().map(|stroke| (**stroke).clone()).collect();
        let hidden = base.iter().map(|stroke| stroke.id.clone()).collect();
        self.drag = Some(Drag::Change(Change { how, from, frame, items, base, strokes, hidden, began: false }));
    }

    pub(super) fn change_to(&mut self, to: Spot, free: bool, cx: &mut Context<Self>) {
        let Some(Drag::Change(mut drag)) = self.drag.take() else { return };
        if !drag.began {
            if vibenote_core::ink::far(drag.from, to) * self.view.zoom < 3. {
                self.drag = Some(Drag::Change(drag));
                return;
            }
            self.keep_past(false);
            drag.began = true;
        }
        let to = self.inside(to);
        let (place, wide, high): (Box<dyn Fn(Spot) -> Spot>, f32, f32) = match drag.how {
            How::Move => {
                let mut by = [to[0] - drag.from[0], to[1] - drag.from[1]];
                if free {
                    if by[0].abs() > by[1].abs() { by[1] = 0. } else { by[0] = 0. }
                }
                let by = stop(&drag.frame, by);
                (Box::new(move |spot| [spot[0] + by[0], spot[1] + by[1]]), 1., 1.)
            }
            How::Scale(corner) => {
                let f = drag.frame;
                let (anchor, start) = match corner {
                    0 => ([f.right, f.bottom], [f.left, f.top]),
                    1 => ([f.left, f.bottom], [f.right, f.top]),
                    2 => ([f.left, f.top], [f.right, f.bottom]),
                    _ => ([f.right, f.top], [f.left, f.bottom]),
                };
                let part = |axis: usize| {
                    let whole = start[axis] - anchor[axis];
                    let now = start[axis] + to[axis] - drag.from[axis] - anchor[axis];
                    if whole.abs() < 1. { 1. } else { (now / whole).max(0.05) }
                };
                let (mut x, mut y) = (part(0), part(1));
                if drag.strokes.is_empty() && drag.items.iter().all(|item| item.kind == Kind::Text) {
                    y = 1.;
                } else if !free {
                    x = if f.wide() > f.high() { x } else { y };
                    y = x;
                }
                (Box::new(move |spot| [anchor[0] + (spot[0] - anchor[0]) * x, anchor[1] + (spot[1] - anchor[1]) * y]), x, y)
            }
            How::Turn => {
                let middle = drag.frame.middle();
                let mut angle = (to[1] - middle[1]).atan2(to[0] - middle[0]) + std::f32::consts::FRAC_PI_2;
                if free {
                    let step = std::f32::consts::PI / 12.;
                    angle = (angle / step).round() * step;
                }
                let (sin, cos) = angle.sin_cos();
                let turn = move |spot: Spot| {
                    let (x, y) = (spot[0] - middle[0], spot[1] - middle[1]);
                    [middle[0] + x * cos - y * sin, middle[1] + x * sin + y * cos]
                };
                (Box::new(turn), 1., 1.)
            }
        };
        for old in &drag.items {
            let size = self.frame_of(old);
            let Some(item) = self.page.item_mut(&old.id) else { continue };
            [item.x, item.y] = place([old.x, old.y]).map(round);
            if wide != 1. || high != 1. {
                let least = if old.kind == Kind::Text { 80. } else { 16. };
                item.w = Some(round(size.wide() * wide).max(least));
                if old.kind != Kind::Text {
                    item.h = Some(round(old.h.unwrap_or(size.high()) * high).max(16.));
                }
            }
        }
        drag.strokes = drag.base.iter().map(|stroke| change(stroke, &place, wide.min(high))).collect();
        self.drag = Some(Drag::Change(drag));
        cx.notify();
    }

    pub(super) fn end_change(&mut self, drag: Change, cx: &mut Context<Self>) {
        if !drag.began {
            return;
        }
        if !drag.strokes.is_empty() {
            let mut new =
                drag.strokes.into_iter().map(Arc::new).map(|stroke| (stroke.id.clone(), stroke)).collect::<std::collections::HashMap<_, _>>();
            Arc::make_mut(&mut self.page.strokes).iter_mut().for_each(|stroke| {
                if let Some(changed) = new.remove(&stroke.id) {
                    *stroke = changed;
                }
            });
        }
        self.touch(cx);
    }
}
