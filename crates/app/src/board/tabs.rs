use super::{Board, Said, Tool};
use crate::strips::Mode;
use crate::theme::Colors;
use crate::ui::widgets::{split, tool_button};
use gpui::{ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, Stateful, div, prelude::*, px};

const NARROW: f32 = 640.;
const MIDDLE: f32 = 760.;

impl Board {
    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode != Mode::Table {
            self.last = self.mode;
        }
        self.pop = None;
        match mode {
            Mode::Draw if matches!(self.tool, Tool::Point | Tool::Hand) => self.choose(Tool::Pen, cx),
            Mode::Draw => {}
            _ if self.tool != Tool::Point => self.choose(Tool::Point, cx),
            _ => {}
        }
        self.mode = mode;
        cx.notify();
    }

    pub(super) fn leave_table(&mut self) {
        if self.mode == Mode::Table && !self.in_table() {
            self.mode = self.last;
        }
    }

    fn tab(&self, mode: Mode, slim: bool, edge: f32, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = mode == self.mode;
        let color = match (on, mode) {
            (_, Mode::Table) => c.accent,
            (true, _) => c.text,
            _ => c.mid,
        };
        let hover = c.hover;
        div()
            .id(mode.key())
            .relative()
            .h_full()
            .flex()
            .flex_none()
            .items_center()
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .child(div().px(px(edge)).py(px(3.)).rounded(px(7.)).hover(move |style| style.bg(hover)).child(mode.name()))
            .when(on && !slim, |tab| tab.child(div().absolute().left(px(edge)).right(px(edge)).bottom_0().h(px(2.)).rounded_full().bg(c.accent)))
            .on_click(cx.listener(move |board, event: &ClickEvent, window, cx| {
                let slim = board.book.read(cx).saved.slim;
                if slim || event.click_count() == 2 {
                    board.run("view.tools", window, cx);
                }
                if mode != board.mode {
                    board.set_mode(mode, cx);
                }
            }))
    }

    pub(super) fn tabs(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let saved = &self.book.read(cx).saved;
        let (slim, starred) = (saved.slim, saved.desk_now().starred.contains(&self.page.path));
        let wide = if self.area.size.width > px(0.) { self.area.size.width.as_f32() } else { f32::MAX };
        let edge = if wide < NARROW { 7. } else { 11. };
        let extra = self.in_table().then_some(Mode::Table);
        let tabs: Vec<_> = Mode::ALL.into_iter().chain(extra).map(|mode| self.tab(mode, slim, edge, c, cx)).collect();
        let step = |id: &'static str, on: bool, cx: &mut Context<Self>| self.button(id, false, c, cx).when(!on, |button| button.opacity(0.35));
        let strip = self.mode.key();
        div()
            .h(px(36.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(1.))
            .px(px(8.))
            .bg(c.panel)
            .on_mouse_down(MouseButton::Right, cx.listener(move |_, event: &MouseDownEvent, _, cx| cx.emit(Said::Strip(event.position, strip))))
            .child(div().flex_1().min_w_0().h_full().flex().overflow_hidden().children(tabs))
            .when(wide >= NARROW, |bar| {
                bar.child(step("edit.undo", self.can_undo(), cx)).child(step("edit.redo", self.can_redo(), cx)).child(split(c))
            })
            .when(wide >= MIDDLE, |bar| bar.child(self.button("view.present", false, c, cx)).child(self.button("page.star", starred, c, cx)))
            .child(tool_button("more", "more", false, c).on_click(cx.listener(|_, event: &ClickEvent, _, cx| cx.emit(Said::More(event.position())))))
            .child(split(c))
            .child(self.face_button("view.tools", if slim { "down" } else { "up" }, false, c, cx))
    }
}
