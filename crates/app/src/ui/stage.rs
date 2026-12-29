use super::window::Main;
use gpui::{Context, Window};

pub fn flip(window: &Window) {
    if !cfg!(feature = "drive") {
        window.toggle_fullscreen();
    }
}

impl Main {
    pub(super) fn present(&mut self, here: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board() else { return };
        (self.menu, self.over) = (None, None);
        board.update(cx, |board, cx| board.begin_show(here, cx));
        self.refocus(window, cx);
        self.grown = !window.is_fullscreen();
        if self.grown {
            flip(window);
        }
    }

    pub(super) fn end_present(&mut self, window: &mut Window, _: &mut Context<Self>) {
        if std::mem::take(&mut self.grown) && window.is_fullscreen() {
            flip(window);
        }
    }
}
