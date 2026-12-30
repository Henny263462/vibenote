use super::{Board, Place, Said};
use crate::book::Told;
use gpui::{Context, TaskExt};
use std::time::Duration;
use vibenote_core::page::Page;
use vibenote_core::text::merge::{hunks, shifted};
use vibenote_lang::{t, tf};

impl Board {
    pub(super) fn hear(&mut self, told: &Told, cx: &mut Context<Self>) {
        match told {
            Told::Moved(moved) => {
                if let Some(new) = went(&self.page.path, moved) {
                    self.page.path = new;
                    self.page.layout.title = vibenote_core::vault::title(&self.page.path).into();
                    if self.live.is_none() {
                        self.refresh(cx);
                    }
                    cx.notify();
                }
            }
            Told::Touched(paths) => {
                let mine = |path: &String| *path == self.page.path || path.strip_prefix(&self.page.path).is_some_and(|rest| rest.starts_with('/'));
                match self.live.is_some() {
                    true => self.reread_ink(paths, cx),
                    false if paths.iter().any(mine) => self.refresh(cx),
                    false => {}
                }
                let files: Vec<_> = paths.iter().filter(|path| !path.ends_with(".md")).map(|path| self.vault.at(path)).collect();
                self.pictures.renew(&files);
                cx.notify();
            }
            Told::Opened | Told::Gone(_) | Told::Problem(_) | Told::Note(_) | Told::Called | Told::Brought => {}
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let (vault, path, known) = (self.vault.clone(), self.page.path.clone(), self.page.mark());
        let work = cx.background_executor().spawn(async move { Page::load(&vault, &path) });
        cx.spawn(async move |this, cx| {
            let Ok(new) = work.await else { return };
            let _ = this.update(cx, |board, cx| {
                if board.live.is_some() {
                } else if board.page.mark() == known {
                    board.adopt(new, cx)
                } else {
                    board.refresh(cx)
                }
            });
        })
        .detach();
    }

    fn adopt(&mut self, new: Page, cx: &mut Context<Self>) {
        let page = &self.page;
        let same = new.texts == page.texts && new.layout.items == page.layout.items && new.layout.background == page.layout.background;
        let mut new = new;
        new.shared = page.shared;
        if new.path != page.path || page.is_changed() || self.drag.is_some() {
            return;
        }
        if same && new.strokes == page.strokes {
            self.page = new;
            return;
        }
        self.keep_past(false);
        self.page = new;
        self.after_swap();
        cx.notify();
    }

    pub(super) fn after_swap(&mut self) {
        let page = &self.page;
        self.picked.items.retain(|id| page.item(id).is_some());
        self.picked.strokes.retain(|id| page.strokes.iter().any(|stroke| stroke.id == *id));
        self.edit = self.edit.take().and_then(|mut edit| {
            if let Place::Item(id) = &edit.place {
                let text = page.text(page.item(id)?)?;
                if **text != *edit.buffer.text {
                    let steps = hunks(&edit.buffer.text, text);
                    edit.buffer.text = text.to_string();
                    edit.buffer.anchor = edit.buffer.near(shifted(edit.buffer.anchor, &steps));
                    edit.buffer.head = edit.buffer.near(shifted(edit.buffer.head, &steps));
                    edit.marked = None;
                }
            }
            Some(edit)
        });
    }

    pub fn touch(&mut self, cx: &mut Context<Self>) {
        if self.is_barred(cx) {
            return self.refuse(cx);
        }
        self.heard = None;
        self.dirty = true;
        self.push_soon(cx);
        cx.notify();
        self.saving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(700)).await;
            let _ = this.update(cx, |board, cx| board.save(cx));
        }));
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        self.saving = None;
        if self.live.is_some() {
            if std::mem::take(&mut self.dirty) && self.vault.at(&self.page.path).exists() {
                self.push(cx);
                self.keep_version(cx);
            }
            return;
        }
        if !self.page.is_changed() || !self.vault.at(&self.page.path).exists() {
            return;
        }
        self.keep_version(cx);
        match self.page.save(&self.vault) {
            Ok(both) if both.is_empty() => {}
            Ok(both) => cx.emit(Said::Note(tf("Changed elsewhere, both versions kept: {}", &[&both.join(", ")]))),
            Err(error) => cx.emit(Said::Problem(tf("Saving failed: {}", &[&format!("{error:#}")]))),
        }
        self.book.update(cx, |book, cx| book.read(cx));
    }

    fn keep_version(&self, cx: &mut Context<Self>) {
        let (page, vault) = (self.page.clone(), self.vault.clone());
        cx.background_executor().spawn(async move { page.remember(&vault) }).detach_and_log_err(cx);
    }

    pub(super) fn refuse(&mut self, cx: &mut Context<Self>) {
        self.page.revert();
        self.past = Default::default();
        self.drag = None;
        self.after_swap();
        if self.warned.is_none_or(|when| when.elapsed() > Duration::from_secs(3)) {
            self.warned = Some(std::time::Instant::now());
            cx.emit(Said::Note(t("You can only read here.").into()));
        }
        cx.notify();
    }

    pub fn return_to(&mut self, version: &vibenote_core::page::Version, cx: &mut Context<Self>) {
        self.keep_past(false);
        match self.page.return_to(version) {
            Ok(()) => {
                self.after_swap();
                self.touch(cx);
            }
            Err(error) => cx.emit(Said::Problem(format!("{error:#}"))),
        }
    }
}

fn went(path: &str, moved: &[(String, String)]) -> Option<String> {
    let new = vibenote_core::index::follow(path, moved);
    (new != path).then_some(new)
}
