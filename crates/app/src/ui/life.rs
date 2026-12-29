use super::widgets::{icon, main_button};
use super::window::{Main, Tab};
use crate::book::book;
use crate::theme::Colors;
use gpui::{Context, Div, Window, WindowBounds, div, prelude::*, px};

impl Main {
    pub fn save_all(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            if let Tab::Page(board, _) = tab {
                board.update(cx, |board, cx| board.save(cx));
            }
        }
        book(cx).read(cx).saved.store();
    }

    pub fn leave_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (0..self.tabs.len()).for_each(|index| self.leave(index, cx));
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
        let new = main_button("blank-new", "Neue Seite", c).on_click(cx.listener(|main, _, window, cx| main.run("page.new", window, cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .child(icon("logo", 44., c.track))
            .child(div().text_color(c.low).child("Keine Seite offen"))
            .child(new)
    }
}
