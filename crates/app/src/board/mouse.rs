use super::handles::{Change, How};
use super::hover::Over;
use super::pen::Draw;
use super::{Board, Place, Said, Tool};
use crate::sheet::Act;
use gpui::{Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent, Window, point, px};
use vibenote_core::ink::{Frame, Spot, far};
use vibenote_core::markdown::Target;
use vibenote_core::model::Kind;
use vibenote_core::page::MAIN;

pub enum Drag {
    Pan { from: Point<Pixels>, at: Spot },
    Select,
    Marquee { from: Spot, to: Spot, keep: bool },
    Lasso(Vec<Spot>),
    Draw(Draw),
    Rub { at: Spot, hit: bool },
    Change(Change),
    Widen { id: String, from: Spot, wide: f32, began: bool },
}

impl Board {
    pub(super) fn down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.focus.clone();
        window.focus(&focus, cx);
        self.mouse = event.position;
        (self.suggest, self.pop) = (None, None);
        self.close_maker(cx);
        let spot = self.spot(event.position);
        match event.button {
            MouseButton::Middle => return self.pan(event.position),
            MouseButton::Right => return self.menu(event.position, cx),
            MouseButton::Left => {}
            _ => return,
        }
        if self.space || self.tool == Tool::Hand {
            return self.pan(event.position);
        }
        let held = event.modifiers;
        let over = self.over_at(event.position, held.control);
        if matches!(self.tool, Tool::Point | Tool::Lasso) {
            let how = match over {
                Over::Corner(corner) => Some(How::Scale(corner)),
                Over::Turn => Some(How::Turn),
                Over::Picked if event.click_count < 2 && !held.shift && !held.control => Some(How::Move),
                _ => None,
            };
            if let Some(how) = how {
                return self.begin_change(how, spot, cx);
            }
        }
        match self.tool {
            Tool::Pen => return self.begin_draw(spot, 0.5, None, cx),
            Tool::Form(form) => return self.begin_draw(spot, 0.5, Some(form), cx),
            Tool::Rub => return self.begin_rub(spot, cx),
            Tool::Lasso => {
                self.picked.clear();
                self.drag = Some(Drag::Lasso(vec![spot]));
                return cx.notify();
            }
            _ => {}
        }
        self.press(over, spot, event, cx);
    }

    fn press(&mut self, over: Over, spot: Spot, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let (keep, twice) = (event.modifiers.shift || event.modifiers.control, event.click_count >= 2);
        match over {
            Over::Title => self.press_text(Place::Title, event, cx),
            Over::Math(id) => {
                let found = self.formula_at(&id, event.position);
                self.press_text(Place::Item(id), event, cx);
                self.drag = None;
                if let Some(found) = found {
                    self.open_maker(found, cx);
                }
            }
            Over::Text(id) => self.press_text(Place::Item(id), event, cx),
            Over::Link(target) => cx.emit(Said::Follow(target, event.modifiers.control)),
            Over::Check(id, at) => self.tick(&id, at, cx),
            Over::Hot(id, Act::Whole(_)) if !twice => self.press_text(Place::Item(id), event, cx),
            Over::Hot(id, act) => self.act(&id, act, event, cx),
            Over::Edge(id) => {
                let wide = self.page.item(&id).map_or(0., |item| self.width(item));
                self.drag = Some(Drag::Widen { id, from: spot, wide, began: false });
            }
            Over::Grip(id) => {
                self.pick_item(&id, keep, cx);
                if !keep {
                    self.begin_change(How::Move, spot, cx);
                }
            }
            Over::Thing(id) if twice => self.open_thing(&id, cx),
            Over::Thing(id) => {
                self.pick_item(&id, keep, cx);
                self.begin_change(How::Move, spot, cx);
            }
            Over::Stroke(id) => {
                self.pick_stroke(&id, keep, cx);
                self.begin_change(How::Move, spot, cx);
            }
            Over::Picked if twice => {
                let id = self
                    .page
                    .layout
                    .items
                    .iter()
                    .find(|item| self.picked.items.contains(&item.id) && self.frame_of(item).holds(spot))
                    .map(|item| (item.id.clone(), item.kind));
                match id {
                    Some((id, Kind::Text)) => self.press_text(Place::Item(id), event, cx),
                    Some((id, _)) => self.open_thing(&id, cx),
                    None => {}
                }
            }
            _ if self.near_main(spot) && !keep => self.press_text(Place::Item(MAIN.into()), event, cx),
            _ => self.drag = Some(Drag::Marquee { from: spot, to: spot, keep }),
        }
    }

    fn press_text(&mut self, place: Place, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let at = self.index_at(&place, event.position);
        let extend = event.modifiers.shift && self.edit.as_ref().is_some_and(|edit| edit.place == place);
        if extend {
            self.set_head(at, cx);
        } else {
            self.start(place, at, cx);
            if let Some(edit) = &mut self.edit {
                let range = match event.click_count {
                    2 => edit.buffer.word_at(at),
                    3 => edit.buffer.line(at),
                    _ => edit.buffer.head..edit.buffer.head,
                };
                edit.buffer.select(range);
            }
        }
        self.drag = Some(Drag::Select);
    }

    pub(super) fn index_at(&self, place: &Place, at: Point<Pixels>) -> usize {
        let (Some(origin), Some(laid)) = (self.origin(place), self.sheets.get(Self::sheet_key(place))) else { return 0 };
        laid.sheet.at(at - self.dot(origin))
    }

    fn set_head(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.edit
            && edit.buffer.head != at
        {
            edit.buffer.head = edit.buffer.near(at);
            edit.goal = None;
            self.lit = true;
            self.reveal = true;
            cx.notify();
        }
    }

    fn pan(&mut self, from: Point<Pixels>) {
        self.drag = Some(Drag::Pan { from, at: self.view.at });
    }

    fn menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.aimed = None;
        match self.over_at(at, false) {
            Over::Text(id) | Over::Math(id) => {
                let place = Place::Item(id);
                let index = self.index_at(&place, at);
                let inside = self.edit.as_ref().is_some_and(|edit| edit.place == place && edit.buffer.range().contains(&index));
                if !inside {
                    self.start(place, index, cx);
                }
            }
            Over::Grip(id) | Over::Thing(id) if !self.picked.items.contains(&id) => self.pick_item(&id, false, cx),
            Over::Stroke(id) => self.pick_stroke(&id, false, cx),
            Over::Hot(id, act) => self.aim_at(&id, &act, at, cx),
            Over::Nothing if self.near_main(self.spot(at)) => self.begin_text(cx),
            Over::Nothing => self.start(Place::Fresh(snap(self.spot(at))), 0, cx),
            _ => {}
        }
        cx.emit(Said::Menu(at));
    }

    pub(super) fn moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.mouse = event.position;
        let spot = self.spot(event.position);
        let shift = event.modifiers.shift;
        match &mut self.drag {
            None => {
                self.feel(cx);
                if self.has_mark() {
                    cx.notify();
                }
            }
            Some(Drag::Pan { from, at }) => {
                let (by, z) = (event.position - *from, self.view.zoom);
                self.view.at = [at[0] - by.x.as_f32() / z, at[1] - by.y.as_f32() / z];
                self.hold();
                cx.notify();
            }
            Some(Drag::Select) => {
                if let Some(place) = self.edit.as_ref().map(|edit| edit.place.clone()) {
                    let at = self.index_at(&place, event.position);
                    self.set_head(at, cx);
                }
            }
            Some(Drag::Marquee { to, .. }) => {
                *to = spot;
                cx.notify();
            }
            Some(Drag::Lasso(spots)) => {
                spots.push(spot);
                cx.notify();
            }
            Some(Drag::Draw(_)) => self.draw_to(spot, 0.5, shift, cx),
            Some(Drag::Rub { .. }) => self.rub_to(spot, cx),
            Some(Drag::Change(_)) => self.change_to(spot, shift, cx),
            Some(Drag::Widen { id, from, wide, began }) => {
                let (id, new, first) = (id.clone(), (*wide + spot[0] - from[0]).max(80.).round(), !*began);
                *began = true;
                if first {
                    self.keep_past(false);
                }
                if let Some(item) = self.page.item_mut(&id) {
                    item.w = Some(new);
                }
                self.touch(cx);
            }
        }
    }

    pub(super) fn up(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.release(self.spot(event.position), cx);
        self.mouse = event.position;
        self.feel(cx);
    }

    pub(super) fn release(&mut self, spot: Spot, cx: &mut Context<Self>) {
        let z = self.view.zoom;
        match self.drag.take() {
            Some(Drag::Marquee { from, keep, .. }) if far(from, spot) * z > 5. => self.pick_frame(&Frame::between(from, spot), keep, cx),
            Some(Drag::Marquee { keep: true, .. }) => {}
            Some(Drag::Marquee { from, .. }) => self.start(Place::Fresh(snap(from)), 0, cx),
            Some(Drag::Lasso(spots)) if spots.len() > 2 => self.pick_loop(&spots, cx),
            Some(Drag::Draw(draw)) => self.end_draw(draw, cx),
            Some(Drag::Rub { hit, .. }) => {
                if hit {
                    self.touch(cx)
                } else {
                    self.forget_past()
                }
            }
            Some(Drag::Change(change)) => self.end_change(change, cx),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let mut by = event.delta.pixel_delta(px(56.));
        if event.modifiers.control {
            return self.zoom_to(self.view.zoom * (by.y.as_f32() * 0.0022).exp(), event.position, cx);
        }
        if event.modifiers.shift && by.x == px(0.) {
            by = point(by.y, px(0.));
        }
        self.scroll(by, cx);
        self.mouse = event.position;
    }

    fn tick(&mut self, id: &str, at: usize, cx: &mut Context<Self>) {
        let place = Place::Item(id.to_string());
        if self.edit.as_ref().is_some_and(|edit| edit.place == place) {
            return self.alter(false, cx, |buffer| {
                buffer.tick(at);
            });
        }
        let Some((src, text)) = self.page.item(id).and_then(|item| Some((item.src.clone(), self.page.text(item)?.to_string()))) else { return };
        let mut buffer = vibenote_core::text::Buffer::new(text);
        if buffer.tick(at) {
            self.keep_past(false);
            self.page.texts.insert(src, buffer.text.into());
            self.touch(cx);
        }
    }

    pub fn follow_here(&self) -> Option<Target> {
        let edit = self.edit.as_ref()?;
        let laid = self.sheets.get(Self::sheet_key(&edit.place))?;
        let caret = laid.sheet.caret(edit.buffer.head);
        laid.sheet
            .target(caret.origin + point(px(2.), caret.size.height / 2.))
            .or_else(|| laid.sheet.target(caret.origin + point(px(-2.), caret.size.height / 2.)))
    }
}

pub fn snap(spot: Spot) -> Spot {
    [spot[0].round().max(-40.), (spot[1] - 12.).round()]
}
