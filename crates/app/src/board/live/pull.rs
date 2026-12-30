use super::pads::{Pad, is_ink};
use super::{Live, carry};
use crate::board::{Board, Edit, Place};
use crate::cloud::cloud;
use gpui::{App, Context};
use std::collections::HashSet;
use std::sync::Arc;
use vibenote_core::model::Kind;
use vibenote_core::page::{Page, Scene};
use vibenote_core::text::merge::{hunks, shifted};

impl Board {
    pub(super) fn pull(&mut self, cx: &mut Context<Self>) {
        let Some(mut live) = self.live.take() else { return };
        if carry(live.doc.loro(), &live.twin).is_ok() {
            let raw = live.twin.get_text("text").to_string();
            let same = raw == live.raw;
            let mut new = if same { live.base.clone() } else { Page::draft(&raw) };
            let (fresh, whole) = self.attach(&mut live, &new, cx);
            let drawn = live.renew();
            new.strokes = if whole && (drawn || fresh) { live.drawn() } else { live.base.strokes.clone() };
            if fresh && whole {
                let old: HashSet<&str> = live.base.strokes.iter().map(|stroke| stroke.id.as_str()).collect();
                live.base.strokes = Arc::new(new.strokes.iter().filter(|stroke| old.contains(stroke.id.as_str())).cloned().collect());
            }
            if !same || drawn || fresh {
                self.take_over(&mut live, raw, new, cx);
                self.live = Some(live);
                if self.page.is_changed() && self.drag.is_none() {
                    self.push_soon(cx);
                }
                return;
            }
        }
        self.live = Some(live);
    }

    fn attach(&self, live: &mut Live, new: &Scene, cx: &App) -> (bool, bool) {
        let inks: Vec<&str> = new.items.iter().filter(|item| item.kind == Kind::Ink).map(|item| item.src.as_str()).collect();
        let now = |src: &str| {
            let file = self.page.asset(&self.vault, src);
            let path = file.strip_prefix(&self.vault.root).ok()?.to_string_lossy().replace('\\', "/");
            cloud(cx).read(cx).page(&live.space, &path).filter(is_ink)
        };
        let before = live.pads.len();
        live.pads.retain(|pad| inks.contains(&pad.src.as_str()) && now(&pad.src).is_none_or(|doc| doc.id() == pad.doc.id()));
        let mut fresh = live.pads.len() != before;
        for src in &inks {
            if live.pads.iter().any(|pad| pad.src == *src) {
                continue;
            }
            if let Some(doc) = now(src) {
                live.pads.push(Pad::new(src, doc));
                fresh = true;
            }
        }
        (fresh, live.pads.len() == inks.len())
    }

    fn take_over(&mut self, live: &mut Live, raw: String, new: Scene, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut live.base, new);
        live.raw = raw;
        self.past.learn(&old, &live.base);
        let mine = self.page.scene();
        let mut next = mine.clone();
        next.take_in(&old, &live.base, false);
        for item in next.items.iter_mut().filter(|item| item.kind == Kind::Image) {
            if live.base.items.iter().any(|new| new.id == item.id && new.kind == Kind::Ink) {
                item.kind = Kind::Ink;
            }
        }
        for (src, new) in &next.texts {
            if let Some(old) = mine.texts.get(src).filter(|old| !Arc::ptr_eq(old, new)) {
                self.others.shift(src, old, new);
            }
        }
        self.keep_maker(&next);
        self.page.show(next);
        self.page.meet(&live.raw, &live.base);
        self.after_swap();
        cx.notify();
    }

    fn keep_maker(&mut self, next: &Scene) {
        let Some(Edit { place: Place::Item(id), buffer, .. }) = &self.edit else { return };
        let (Some(maker), Some(new)) = (&mut self.maker, next.texts.get(if *id == vibenote_core::page::MAIN { "" } else { id })) else { return };
        let steps = hunks(&buffer.text, new);
        let whole = maker.found.whole.clone();
        if steps.iter().any(|step| step.start < whole.end && whole.start < step.end) {
            self.maker = None;
            return;
        }
        for range in [&mut maker.found.whole, &mut maker.found.inner] {
            *range = shifted(range.start, &steps)..shifted(range.end, &steps);
        }
    }

    pub(in crate::board) fn reread_ink(&mut self, paths: &[String], cx: &mut Context<Self>) {
        let Some(live) = &self.live else { return };
        let loose = live.base.items.iter().filter(|item| item.kind == Kind::Ink && live.pads.iter().all(|pad| pad.src != item.src));
        let files: Vec<_> = loose.map(|item| self.page.asset(&self.vault, &item.src)).collect();
        if !paths.iter().any(|path| files.contains(&self.vault.at(path))) {
            return;
        }
        let Ok(page) = Page::load(&self.vault, &self.page.path) else { return };
        let Some(mut live) = self.live.take() else { return };
        if page.strokes != live.base.strokes {
            let new = Scene { strokes: page.strokes, ..live.base.clone() };
            let raw = live.raw.clone();
            self.take_over(&mut live, raw, new, cx);
        }
        self.live = Some(live);
    }
}
