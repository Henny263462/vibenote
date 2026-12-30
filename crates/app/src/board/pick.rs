use super::Board;
use super::view::stop;
use gpui::Context;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use vibenote_core::ink::{Frame, Spot, change, inside};
use vibenote_core::model::{Item, Kind};

#[derive(Clone, Debug, Default)]
pub struct Picked {
    pub items: BTreeSet<String>,
    pub strokes: HashSet<String>,
}

impl Picked {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.strokes.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

impl Board {
    pub fn pick_item(&mut self, id: &str, keep: bool, cx: &mut Context<Self>) {
        if !keep {
            self.picked.clear();
        }
        self.finish(cx);
        if !self.picked.items.remove(id) {
            self.picked.items.insert(id.into());
        }
        cx.notify();
    }

    pub fn pick_stroke(&mut self, id: &str, keep: bool, cx: &mut Context<Self>) {
        if !keep {
            self.picked.clear();
        }
        self.finish(cx);
        if !self.picked.strokes.remove(id) {
            self.picked.strokes.insert(id.into());
        }
        cx.notify();
    }

    pub fn pick_frame(&mut self, frame: &Frame, keep: bool, cx: &mut Context<Self>) {
        if !keep {
            self.picked.clear();
        }
        self.finish(cx);
        let items: Vec<String> = self
            .page
            .layout
            .items
            .iter()
            .filter(|item| self.is_free(item) && frame.meets(&self.frame_of(item)) && (item.kind == Kind::Text || frame.covers(&self.frame_of(item))))
            .map(|item| item.id.clone())
            .collect();
        self.picked.items.extend(items);
        self.picked.strokes.extend(self.strokes_in(frame));
        cx.notify();
    }

    pub fn pick_loop(&mut self, spots: &[Spot], cx: &mut Context<Self>) {
        self.picked.clear();
        self.finish(cx);
        let area = vibenote_core::ink::bounds(spots.iter().copied());
        self.picked.strokes = self.page.strokes.iter().filter(|stroke| inside(spots, stroke)).map(|stroke| stroke.id.clone()).collect();
        let items = self.page.layout.items.iter().filter(|item| self.is_free(item) && area.covers(&self.frame_of(item)));
        self.picked.items = items.map(|item| item.id.clone()).collect();
        cx.notify();
    }

    fn is_free(&self, item: &Item) -> bool {
        item.kind != Kind::Ink && !item.locked
    }

    pub fn pick_all(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        self.picked.items = self.page.layout.items.iter().filter(|item| self.is_free(item)).map(|item| item.id.clone()).collect();
        self.picked.strokes = self.page.strokes.iter().map(|stroke| stroke.id.clone()).collect();
        cx.notify();
    }

    pub fn delete_picked(&mut self, cx: &mut Context<Self>) {
        if self.picked.is_empty() {
            return;
        }
        self.keep_past(false);
        let picked = std::mem::take(&mut self.picked);
        picked.items.iter().for_each(|id| self.page.remove(id));
        if !picked.strokes.is_empty() {
            Arc::make_mut(&mut self.page.strokes).retain(|stroke| !picked.strokes.contains(&stroke.id));
        }
        self.touch(cx);
    }

    pub fn nudge(&mut self, by: Spot, cx: &mut Context<Self>) {
        self.keep_past(true);
        let by = self.picked_frame().map_or(by, |frame| stop(&frame, by));
        let picked = self.picked.clone();
        for item in self.page.layout.items.iter_mut().filter(|item| picked.items.contains(&item.id)) {
            (item.x, item.y) = (item.x + by[0], item.y + by[1]);
        }
        if !picked.strokes.is_empty() {
            for stroke in Arc::make_mut(&mut self.page.strokes).iter_mut().filter(|stroke| picked.strokes.contains(&stroke.id)) {
                *stroke = Arc::new(change(stroke, |spot| [spot[0] + by[0], spot[1] + by[1]], 1.));
            }
        }
        self.touch(cx);
    }

    pub fn restyle(&mut self, color: Option<&str>, width: Option<f32>, cx: &mut Context<Self>) {
        if self.picked.strokes.is_empty() {
            return;
        }
        self.keep_past(false);
        for stroke in Arc::make_mut(&mut self.page.strokes).iter_mut().filter(|stroke| self.picked.strokes.contains(&stroke.id)) {
            let stroke = Arc::make_mut(stroke);
            if let Some(color) = color {
                stroke.color = color.into();
            }
            if let Some(width) = width {
                stroke.width = width;
            }
        }
        self.touch(cx);
    }

    pub fn layer(&mut self, front: bool, cx: &mut Context<Self>) {
        if self.picked.items.is_empty() {
            return;
        }
        self.keep_past(false);
        let (top, low) = (self.page.top(), self.page.layout.items.iter().map(|item| item.z).min().unwrap_or(0));
        for item in self.page.layout.items.iter_mut().filter(|item| self.picked.items.contains(&item.id)) {
            item.z = if front { top + 1 } else { low - 1 };
        }
        self.touch(cx);
    }

    pub fn lock(&mut self, cx: &mut Context<Self>) {
        self.keep_past(false);
        let picked = std::mem::take(&mut self.picked.items);
        self.picked.clear();
        self.page.layout.items.iter_mut().filter(|item| picked.contains(&item.id)).for_each(|item| item.locked = true);
        self.touch(cx);
    }

    pub fn unlock_all(&mut self, cx: &mut Context<Self>) {
        self.keep_past(false);
        self.page.layout.items.iter_mut().for_each(|item| item.locked = false);
        self.touch(cx);
    }
}
