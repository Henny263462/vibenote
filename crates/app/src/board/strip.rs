use super::bars::tool_name;
use super::{Board, Said, Tool};
use crate::commands::{find, keys_of, spell};
use crate::pointer::shield;
use crate::strips::{self, FORMS, Mode, PENS, SPLIT};
use crate::theme::Colors;
use crate::ui::widgets::{card, icon, split, tip, tool_button};
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, Stateful, deferred, div, prelude::*, px};
use vibenote_core::model::Shape;
use vibenote_core::text::Look;

const SHAPES: &[Shape] = &[Shape::Line, Shape::Arrow, Shape::Rect, Shape::Ellipse, Shape::Triangle];

#[derive(Clone, Copy, PartialEq)]
pub enum Pop {
    Modes,
    Quill,
    Forms,
    Rub,
}

fn head(id: &str) -> Option<(&'static str, u8)> {
    match id {
        "text.h1" => Some(("H1", 1)),
        "text.h2" => Some(("H2", 2)),
        "text.h3" => Some(("H3", 3)),
        "text.h4" => Some(("H4", 4)),
        _ => None,
    }
}

impl Board {
    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        (self.mode, self.pop) = (mode, None);
        match mode {
            Mode::Draw if !self.is_doc() => self.choose(Tool::Pen, cx),
            _ if self.tool != Tool::Point => self.choose(Tool::Point, cx),
            _ => {}
        }
        self.mode = mode;
        cx.notify();
    }

    pub(super) fn button(&self, id: &'static str, on: bool, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(command) = find(id) else { return div().id(id) };
        let keys = spell(&keys_of(command, &self.book.read(cx).saved.keys));
        let color = if on { c.accent } else { c.mid };
        let label = head(id).map(|(label, _)| div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(color).child(label));
        tool_button(id, if label.is_some() { "" } else { command.icon }, on, c).children(label).tooltip(tip(command.name(), keys)).on_click(
            cx.listener(move |board, _, window, cx| {
                let focus = board.focus.clone();
                window.focus(&focus, cx);
                board.pop = None;
                if !board.run(id, window, cx) {
                    cx.emit(Said::Run(id));
                }
            }),
        )
    }

    fn is_on(&self, id: &str, look: Option<Look>, finger: bool) -> bool {
        match id {
            "text.list" => look == Some(Look::Bullet),
            "text.numbers" => look == Some(Look::Number),
            "text.task" => look == Some(Look::Task),
            "text.quote" => look == Some(Look::Quote),
            "tool.finger" => finger,
            _ if id.starts_with("tool.") => tool_name(self.tool) == id,
            _ => head(id).is_some_and(|(_, level)| look == Some(Look::Heading(level))),
        }
    }

    pub(super) fn under(&self, pop: Pop, button: Stateful<Div>, body: impl FnOnce() -> Div, cx: &mut Context<Self>) -> Div {
        let open = self.pop == Some(pop);
        div().relative().flex_none().child(button).when(open, |spot| {
            let body = body().absolute().top(px(37.)).left_0().occlude().child(shield()).on_mouse_down_out(cx.listener(
                |board, event: &gpui::MouseDownEvent, _, cx| {
                    if event.position.y > board.area.top() {
                        board.pop = None;
                        cx.notify();
                    }
                },
            ));
            spot.child(deferred(body).with_priority(1))
        })
    }

    fn modes(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let hover = c.hover;
        let button = div()
            .id("mode")
            .h(px(30.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(8.))
            .bg(c.hover)
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .child(icon(self.mode.icon(), 15., c.accent))
            .child(self.mode.name())
            .child(icon("down", 13., c.low))
            .on_click(cx.listener(|board, _, _, cx| {
                board.pop = (board.pop != Some(Pop::Modes)).then_some(Pop::Modes);
                cx.notify();
            }));
        let modes = Mode::ALL.into_iter().filter(|mode| *mode != Mode::Draw || !self.is_doc());
        let rows: Vec<_> = modes
            .map(|mode| {
                let on = mode == self.mode;
                div()
                    .id(mode.key())
                    .h(px(34.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(on, |row| row.bg(c.hover))
                    .hover(move |style| style.bg(hover))
                    .child(icon(mode.icon(), 15., if on { c.accent } else { c.low }))
                    .child(mode.name())
                    .on_click(cx.listener(move |board, _, _, cx| board.set_mode(mode, cx)))
            })
            .collect();
        let list = card(c).p(px(5.)).w(px(190.)).flex().flex_col().gap(px(1.)).text_size(px(13.)).children(rows);
        self.under(Pop::Modes, button, || list, cx)
    }

    fn forms(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = if let Tool::Form(_) = self.tool { self.tool } else { Tool::Form(Shape::Rect) };
        let name = if self.tool == now { find(tool_name(now)).map_or("shapes", |command| command.icon) } else { "shapes" };
        let button =
            tool_button("forms", name, self.tool == now, c).tooltip(tip(strips::face(FORMS).1, "")).on_click(cx.listener(move |board, _, _, cx| {
                let pop = (board.pop != Some(Pop::Forms)).then_some(Pop::Forms);
                board.choose(now, cx);
                board.pop = pop;
            }));
        let shapes: Vec<_> = SHAPES.iter().map(|shape| self.button(tool_name(Tool::Form(*shape)), self.tool == Tool::Form(*shape), c, cx)).collect();
        self.under(Pop::Forms, button, || card(c).p(px(4.)).flex().gap(px(2.)).children(shapes), cx)
    }

    pub(super) fn strip(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let look = self.edit.as_ref().filter(|_| self.is_writing()).map(|edit| edit.buffer.look());
        let saved = self.book.read(cx).saved.clone();
        let starred = saved.desk_now().starred.contains(&self.page.path);
        let strip = self.mode.key();
        let tools: Vec<AnyElement> = strips::visible(&saved, strip, &strips::items(strip))
            .into_iter()
            .map(|id| match id {
                SPLIT => split(c).into_any_element(),
                PENS => self.pens(&saved, c, cx).into_any_element(),
                FORMS => self.forms(c, cx).into_any_element(),
                "tool.rub" => self.rubber(&saved, c, cx).into_any_element(),
                _ => self.button(id, self.is_on(id, look, saved.finger), c, cx).into_any_element(),
            })
            .collect();
        let step = |id: &'static str, on: bool, cx: &mut Context<Self>| self.button(id, false, c, cx).when(!on, |button| button.opacity(0.35));
        div()
            .h(px(42.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(1.))
            .px(px(8.))
            .border_b_1()
            .border_color(c.line)
            .bg(c.panel)
            .on_mouse_down(MouseButton::Right, cx.listener(move |_, event: &gpui::MouseDownEvent, _, cx| cx.emit(Said::Strip(event.position, strip))))
            .child(self.modes(c, cx))
            .child(split(c))
            .child(div().flex_1().min_w_0().flex().items_center().gap(px(1.)).overflow_hidden().children(tools))
            .child(step("edit.undo", self.can_undo(), cx))
            .child(step("edit.redo", self.can_redo(), cx))
            .child(split(c))
            .child(self.button("page.star", starred, c, cx))
            .child(
                tool_button("more", "more", false, c)
                    .on_click(cx.listener(|_, event: &gpui::ClickEvent, _, cx| cx.emit(Said::More(event.position())))),
            )
    }
}
