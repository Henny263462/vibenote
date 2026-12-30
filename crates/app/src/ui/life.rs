use super::widgets::{icon, main_button};
use super::window::{Main, Tab};
use crate::book::{Book, Told, book};
use crate::theme::Colors;
use gpui::{Context, Div, Entity, Window, WindowBounds, div, prelude::*, px};
use vibenote_lang::t;

impl Main {
    pub(super) fn hear(&mut self, _: &Entity<Book>, told: &Told, window: &mut Window, cx: &mut Context<Self>) {
        match told {
            Told::Opened => {
                self.restore(window, cx);
                self.answer(window, cx);
            }
            Told::Called => self.answer(window, cx),
            Told::Moved(moved) => {
                self.trail.iter_mut().chain(&mut self.shut).for_each(|path| *path = vibenote_core::index::follow(path, moved));
                let board = self.board();
                self.side.update(cx, |side, cx| side.moved(moved, board, cx));
                self.remember(cx);
            }
            Told::Gone(path) => {
                let inside = |other: &str| other == path || other.strip_prefix(path.as_str()).is_some_and(|rest| rest.starts_with('/'));
                while let Some(index) = self.tabs.iter().position(|tab| matches!(tab, Tab::Page(board, _) if inside(&board.read(cx).page.path))) {
                    self.drop_tab(index, window, cx);
                }
                self.trail.retain(|other| !inside(other));
                self.step = self.step.min(self.trail.len().saturating_sub(1));
            }
            Told::Problem(text) => self.say(text.clone(), true, cx),
            Told::Note(text) => self.say(text.clone(), false, cx),
            Told::Brought if self.over.is_none() => self.say(crate::bring::summary(book(cx).read(cx)), false, cx),
            Told::Brought | Told::Touched(_) => {}
        }
        cx.notify();
    }

    pub(super) fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let untouched = self.tabs.is_empty() && self.trail.is_empty() && self.shut.is_empty();
        if untouched && !book(cx).read(cx).tree.pages().is_empty() {
            self.restore(window, cx);
        }
        cx.notify();
    }

    pub fn save_all(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            if let Tab::Page(board, _) = tab {
                board.update(cx, |board, cx| board.save(cx));
            }
        }
        book(cx).read(cx).saved.store();
    }

    pub(super) fn unsaved(&self, cx: &Context<Self>) -> bool {
        self.tabs.iter().any(|tab| matches!(tab, Tab::Page(board, _) if board.read(cx).page.is_changed()))
    }

    pub fn leave_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (0..self.tabs.len()).for_each(|index| self.leave(index, cx));
        self.save_boards(cx);
        crate::deck::deck(cx).update(cx, |deck, _| deck.shut());
        let (full, bounds) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (false, bounds),
            WindowBounds::Maximized(bounds) | WindowBounds::Fullscreen(bounds) => (true, bounds),
        };
        book(cx).update(cx, |book, _| {
            let place = [bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height].map(|side| side.as_f32());
            (book.saved.place, book.saved.full) = (Some(place), full);
            book.saved.store();
        });
    }

    #[cfg(feature = "drive")]
    pub fn act(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.run(id, window, cx);
    }

    pub(super) fn blank(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let new = main_button("blank-new", t("New page"), c).on_click(cx.listener(|main, _, window, cx| main.run("page.new", window, cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .child(icon("logo", 44., c.track))
            .child(div().text_color(c.low).child(t("No page open")))
            .child(new)
    }
}
