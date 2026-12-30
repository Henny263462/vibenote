use super::{Board, Said};
use gpui::{Bounds, Context, Pixels, Point, point, px, size};
use std::ops::Range;
use vibenote_core::ink::Spot;
use vibenote_core::model::{Item, Kind};
use vibenote_core::text::Buffer;

pub const TITLE: f32 = -92.;
pub const DATE: f32 = -46.;
const NEAR: f32 = 64.;

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Title,
    Item(String),
    Fresh(Spot),
}

pub struct Edit {
    pub place: Place,
    pub buffer: Buffer,
    pub marked: Option<Range<usize>>,
    pub goal: Option<Pixels>,
    pub fresh: bool,
    pub grown: bool,
}

impl Board {
    pub fn start(&mut self, place: Place, at: usize, cx: &mut Context<Self>) {
        self.maker = None;
        let same = self.edit.as_ref().is_some_and(|edit| edit.place == place);
        if !same {
            self.finish(cx);
        }
        let text = match &place {
            Place::Title => self.page.layout.title.clone(),
            Place::Item(id) => match self.page.item(id).and_then(|item| self.page.text(item)) {
                Some(text) => text.to_string(),
                None => return,
            },
            Place::Fresh(_) => String::new(),
        };
        let mut buffer = match self.edit.take() {
            Some(edit) if same && place == Place::Title => edit.buffer,
            _ => Buffer::new(text),
        };
        buffer.go(at, false);
        self.picked.clear();
        self.edit = Some(Edit { place, buffer, marked: None, goal: None, fresh: false, grown: false });
        self.lit = true;
        cx.notify();
    }

    pub fn finish(&mut self, cx: &mut Context<Self>) {
        self.close_maker(cx);
        self.finish_title(cx);
        self.suggest = None;
        let Some(mut edit) = self.edit.take() else { return };
        if let Place::Item(id) = &edit.place
            && edit.buffer.tidy(true)
            && let Some(src) = self.page.item(id).map(|item| item.src.clone())
        {
            self.page.texts.insert(src, edit.buffer.text.as_str().into());
            self.touch(cx);
        }
        if let Place::Item(id) = edit.place
            && edit.buffer.text.trim().is_empty()
        {
            self.page.remove(&id);
            self.touch(cx);
        }
        cx.notify();
    }

    pub(super) fn finish_title(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.edit.take_if(|edit| edit.place == Place::Title) else { return };
        let new = edit.buffer.text.trim();
        if !new.is_empty() && new != self.page.layout.title {
            self.save(cx);
            cx.emit(Said::Rename(new.into()));
        }
    }

    pub fn alter(&mut self, typing: bool, cx: &mut Context<Self>, work: impl FnOnce(&mut Buffer)) {
        if self.is_barred(cx) {
            return self.refuse(cx);
        }
        let Some(mut edit) = self.edit.take() else { return };
        let old = (edit.buffer.text.clone(), edit.buffer.anchor, edit.buffer.head);
        work(&mut edit.buffer);
        if edit.place != Place::Title {
            edit.buffer.tidy(false);
        }
        if edit.place == Place::Title && edit.buffer.text.contains('\n') {
            edit.buffer.text = edit.buffer.text.replace('\n', " ");
            edit.buffer.go(edit.buffer.near(edit.buffer.head), false);
        }
        edit.goal = None;
        let changed = old.0 != edit.buffer.text;
        edit.fresh = changed && typing;
        edit.grown |= changed;
        if changed && edit.place != Place::Title {
            if let Place::Fresh(spot) = edit.place {
                self.keep_past(false);
                edit.place = Place::Item(self.page.begin(spot));
            } else {
                let new = std::mem::replace(&mut edit.buffer, Buffer { text: old.0, anchor: old.1, head: old.2 });
                self.edit = Some(edit);
                self.keep_past(typing);
                edit = self.edit.take().expect("edit");
                self.others.shift(Self::sheet_key(&edit.place), &edit.buffer.text, &new.text);
                edit.buffer = new;
            }
            if let Place::Item(id) = &edit.place
                && let Some(src) = self.page.item(id).map(|item| item.src.clone())
            {
                self.page.texts.insert(src, edit.buffer.text.as_str().into());
            }
            if let Place::Item(id) = &edit.place {
                self.note_typed(id, &edit.buffer, cx);
            }
            self.touch(cx);
        }
        self.edit = Some(edit);
        self.reveal = true;
        self.lit = true;
        if changed {
            self.look_up(cx);
        } else {
            self.suggest = None;
            self.part_past();
        }
        cx.notify();
    }

    pub fn alter_or_start(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&mut Buffer)) {
        if self.edit.as_ref().is_none_or(|edit| edit.place == Place::Title) {
            self.begin_text(cx);
        }
        self.alter(false, cx, work);
    }

    pub(super) fn begin_at(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        match self.text_under(at) {
            Some(place) => {
                let index = self.index_at(&place, at);
                self.start(place, index, cx);
            }
            None => self.start(Place::Fresh(self.free_place(at)), 0, cx),
        }
    }

    pub(super) fn free_place(&self, at: Point<Pixels>) -> Spot {
        let [x, y] = self.spot(at);
        let near = self.page.is_simple() && (-NEAR..NEAR * 2.).contains(&x) && y < NEAR;
        if near { [0., 0.] } else { [x.round().max(-40.), (y - 12.).round()] }
    }

    pub(super) fn text_under(&self, at: Point<Pixels>) -> Option<Place> {
        let spot = self.spot(at);
        let over = |item: &&Item| item.kind == Kind::Text && !item.locked && self.frame_of(item).grow(4.).holds(spot);
        let found = self.page.layout.items.iter().filter(over).max_by_key(|item| item.z)?;
        Some(Place::Item(found.id.clone()))
    }

    pub fn begin_text(&mut self, cx: &mut Context<Self>) {
        let mut texts: Vec<_> = self.page.layout.items.iter().filter(|item| item.kind == Kind::Text).collect();
        texts.sort_by(|a, b| a.y.total_cmp(&b.y));
        match texts.first() {
            Some(first) if first.y < 200. || self.is_doc() => {
                let end = self.page.text(first).map_or(0, |text| text.len());
                self.start(Place::Item(first.id.clone()), end, cx);
            }
            _ => self.start(Place::Fresh([0., 0.]), 0, cx),
        }
    }

    pub fn origin(&self, place: &Place) -> Option<Spot> {
        match place {
            Place::Title => Some([0., TITLE]),
            Place::Item(id) => self.page.item(id).map(|item| [item.x, item.y]),
            Place::Fresh(spot) => Some(*spot),
        }
    }

    pub fn sheet_key(place: &Place) -> &str {
        match place {
            Place::Title => "title",
            Place::Item(id) => id,
            Place::Fresh(_) => "",
        }
    }

    pub fn caret(&self) -> Option<Bounds<Pixels>> {
        let edit = self.edit.as_ref()?;
        let origin = self.dot(self.origin(&edit.place)?);
        if let Place::Fresh(_) = edit.place {
            let letters = self.view.zoom;
            return Some(Bounds::new(origin + point(px(0.), px(2. * letters)), size(px(1.), px(20. * letters))));
        }
        let caret = self.sheets.get(Self::sheet_key(&edit.place))?.sheet.caret(edit.buffer.head);
        Some(Bounds::new(caret.origin + origin, caret.size))
    }

    pub fn is_writing(&self) -> bool {
        self.edit.as_ref().is_some_and(|edit| edit.place != Place::Title)
    }
}
