use super::edit::TITLE;
use super::{Board, Place, Said, Tool};
use crate::sheet::{Act, Deco};
use gpui::{Context, Pixels, Point, point, px};
use vibenote_core::ink::{Frame, Spot, frame, touches};
use vibenote_core::markdown::Target;
use vibenote_core::model::Kind;

#[derive(Clone, Debug, PartialEq)]
pub enum Over {
    Nothing,
    Title,
    Text(String),
    Grip(String),
    Edge(String),
    Link(Target),
    Check(String, usize),
    Math(String),
    Hot(String, Act),
    Thing(String),
    Stroke(String),
    Picked,
    Corner(usize),
    Turn,
}

impl Board {
    pub(super) fn feel(&mut self, cx: &mut Context<Self>) {
        if self.tool != Tool::Point {
            return;
        }
        let over = self.over_at(self.mouse, false);
        if over != self.over || matches!(over, Over::Hot(_, Act::Chart(..) | Act::Sound(_))) {
            self.over = over;
            self.feel_sound(cx);
            cx.notify();
        }
    }

    pub(super) fn over_at(&self, at: Point<Pixels>, control: bool) -> Over {
        let (spot, z) = (self.spot(at), self.view.zoom);
        if let Some(frame) = self.picked_frame() {
            if self.picked.items.is_empty() && crate::board::handles::near(self.turner(&frame), at) {
                return Over::Turn;
            }
            if let Some(corner) = self.corners(&frame).iter().position(|corner| crate::board::handles::near(*corner, at)) {
                return Over::Corner(corner);
            }
            if frame.grow(6. / z).holds(spot) {
                return self.live_part(at, spot, control).unwrap_or(Over::Picked);
            }
        }
        if self.is_title(spot) {
            return Over::Title;
        }
        let mut items: Vec<_> = self.page.layout.items.iter().filter(|item| !item.locked && item.kind != Kind::Ink).collect();
        items.sort_by_key(|item| std::cmp::Reverse((item.kind == Kind::Text, item.z)));
        for item in &items {
            let frame = self.frame_of(item);
            if item.kind != Kind::Text {
                continue;
            }
            let grip = Frame { left: frame.left - 10., top: frame.top - 19., right: frame.right + 12., bottom: frame.top - 4. };
            let edge = Frame { left: frame.right + 5., top: frame.top - 4., right: frame.right + 17., bottom: frame.bottom + 8. };
            if grip.holds(spot) {
                return Over::Grip(item.id.clone());
            }
            if edge.holds(spot) {
                return Over::Edge(item.id.clone());
            }
            if frame.grow(4.).holds(spot) {
                return self.over_text(&item.id, [item.x, item.y], at, control);
            }
        }
        if let Some(stroke) = self.page.strokes.iter().rev().find(|stroke| touches(stroke, spot, 4. / z)) {
            return Over::Stroke(stroke.id.clone());
        }
        let thing = items.iter().find(|item| item.kind != Kind::Text && self.frame_of(item).holds(spot));
        thing.map_or(Over::Nothing, |item| Over::Thing(item.id.clone()))
    }

    fn live_part(&self, at: Point<Pixels>, spot: Spot, control: bool) -> Option<Over> {
        let mut items = self.page.layout.items.iter().filter(|item| item.kind == Kind::Text && self.picked.items.contains(&item.id));
        let item = items.find(|item| self.frame_of(item).holds(spot))?;
        let over = self.over_text(&item.id, [item.x, item.y], at, control);
        matches!(over, Over::Check(..) | Over::Hot(_, Act::Sound(_))).then_some(over)
    }

    pub(super) fn is_title(&self, spot: Spot) -> bool {
        spot[1] > TITLE && spot[1] < TITLE + 42. && spot[0] > -10. && spot[0] < 900.
    }

    fn over_text(&self, id: &str, origin: Spot, at: Point<Pixels>, control: bool) -> Over {
        let whole = || Over::Text(id.to_string());
        let Some(laid) = self.sheets.get(id) else { return whole() };
        let local = at - self.dot(origin);
        for deco in &laid.sheet.decos {
            match deco {
                Deco::Check { area, at, .. } if area.dilate(px(3.)).contains(&local) => return Over::Check(id.to_string(), *at),
                Deco::Hot { area, act: Act::Page(name) } if area.contains(&local) => return Over::Link(Target::Embed(name.clone())),
                Deco::Sound { area, name } if area.contains(&local) => return Over::Hot(id.to_string(), Act::Sound(name.clone())),
                Deco::Hot { area, act } if area.contains(&local) => return Over::Hot(id.to_string(), act.clone()),
                _ => {}
            }
        }
        if self.formula_at(id, at).is_some() {
            return Over::Math(id.to_string());
        }
        if let Some(at) = laid.sheet.stamp(local) {
            return Over::Hot(id.to_string(), Act::When(at));
        }
        let Some(target) = laid.sheet.target(local) else { return whole() };
        let head = self.edit.as_ref().filter(|edit| edit.place == Place::Item(id.to_string())).map(|edit| edit.buffer.head);
        let active = head.is_some_and(|head| {
            laid.sheet.chunks.iter().any(|chunk| chunk.src.start <= head && head <= chunk.src.end && chunk.area.contains(&local))
        });
        match target {
            Target::Math(_) => whole(),
            _ if active && !control => whole(),
            target => Over::Link(target),
        }
    }

    pub fn strokes_in(&self, frame_: &Frame) -> Vec<String> {
        self.page.strokes.iter().filter(|stroke| frame_.covers(&frame(stroke))).map(|stroke| stroke.id.clone()).collect()
    }

    pub(super) fn tick(&mut self, id: &str, at: usize, cx: &mut Context<Self>) {
        self.change_at(id, cx, |buffer| buffer.tick(at));
    }

    pub(super) fn fold(&mut self, id: &str, at: usize, cx: &mut Context<Self>) {
        self.change_at(id, cx, |buffer| buffer.fold(at));
    }

    pub(super) fn jump(&mut self, id: &str, at: usize, cx: &mut Context<Self>) {
        self.start(Place::Item(id.into()), at, cx);
        self.aim = Some((id.into(), at));
    }

    pub fn change_src(&mut self, src: &str, cx: &mut Context<Self>, change: impl FnOnce(&mut vibenote_core::text::Buffer) -> bool) {
        let id = self.page.layout.items.iter().find(|item| item.src == src && item.kind == Kind::Text).map(|item| item.id.clone());
        if let Some(id) = id {
            self.change_at(&id, cx, change);
        }
    }

    pub fn append(&mut self, row: &str, cx: &mut Context<Self>) {
        self.finish(cx);
        self.keep_past(false);
        self.page.append(row);
        self.touch(cx);
        self.save(cx);
    }

    pub(super) fn ask_when(&mut self, id: &str, at: usize, cx: &mut Context<Self>) {
        let Some(item) = self.page.item(id) else { return };
        let buffer = vibenote_core::text::Buffer::new(self.page.text(item).map(|text| text.to_string()).unwrap_or_default());
        if let Some(plan) = buffer.plan_at(at) {
            cx.emit(Said::When(item.src.clone(), at, plan));
        }
    }

    pub(super) fn when_here(&mut self, cx: &mut Context<Self>) {
        self.alter_or_start(cx, |_| {});
        let Some(edit) = &self.edit else { return };
        let (place, at) = (edit.place.clone(), edit.buffer.head);
        match place {
            Place::Item(id) => self.ask_when(&id, at, cx),
            Place::Fresh(_) => {
                self.alter(false, cx, |buffer| buffer.set_look(vibenote_core::text::Look::Task));
                if let Some((Place::Item(id), at)) = self.edit.as_ref().map(|edit| (edit.place.clone(), edit.buffer.head)) {
                    self.ask_when(&id, at, cx);
                }
            }
            Place::Title => {}
        }
    }

    fn change_at(&mut self, id: &str, cx: &mut Context<Self>, change: impl FnOnce(&mut vibenote_core::text::Buffer) -> bool) {
        let place = Place::Item(id.to_string());
        if self.edit.as_ref().is_some_and(|edit| edit.place == place) {
            return self.alter(false, cx, |buffer| {
                change(buffer);
            });
        }
        let Some((src, text)) = self.page.item(id).and_then(|item| Some((item.src.clone(), self.page.text(item)?.to_string()))) else { return };
        let mut buffer = vibenote_core::text::Buffer::new(text);
        if change(&mut buffer) {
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
