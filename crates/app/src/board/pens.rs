use super::quill::{MOST, paint_dot};
use super::strip::Pop;
use super::strokes::color_of;
use super::{Board, Tool};
use crate::commands::find;
use crate::pointer::shield;
use crate::saved::{Quill, Saved};
use crate::theme::{Colors, colors};
use crate::ui::widgets::{card, icon, split, tip, tool_button};
use gpui::{AnyElement, Context, Div, Hsla, MouseButton, Stateful, Window, div, prelude::*, px};
use vibenote_core::model::Nib;
use vibenote_lang::t;

pub const PALETTE: &[&str] =
    &["auto", "#6b7280", "#e5484d", "#d9501c", "#f0a020", "#ffd14a", "#2fa866", "#14a3b8", "#2f7de1", "#7a5af8", "#d6409f", "#8d5a3a"];

#[derive(Clone)]
struct Held {
    index: usize,
    name: &'static str,
    color: Hsla,
}

impl Held {
    fn face(&self, tint: Hsla) -> [AnyElement; 2] {
        [icon(self.name, 16., tint).into_any_element(), div().w(px(16.)).h(px(3.)).rounded_full().bg(self.color).into_any_element()]
    }
}

impl Render for Held {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        card(&c).size(px(32.)).flex().flex_col().items_center().justify_center().gap(px(2.)).children(self.face(c.accent.into()))
    }
}

impl Board {
    fn quill(&self, index: usize, quill: &Quill, now: usize, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.tool == Tool::Pen && index == now;
        let (hover, soft) = (if on { c.soft } else { c.hover }, c.soft);
        let name = if quill.nib == Nib::Marker { "marker" } else { "pen" };
        let label = if quill.nib == Nib::Marker { t("Highlighter") } else { t("Pen") };
        let held = Held { index, name, color: color_of(&quill.color, c) };
        div()
            .id(("quill", index))
            .size(px(30.))
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(on, |button| button.bg(c.soft))
            .hover(move |style| style.bg(hover))
            .tooltip(tip(label, t("right-click to edit")))
            .children(held.face(if on { c.accent } else { c.mid }.into()))
            .on_drag(held, |held, _, _, cx| cx.new(|_| held.clone()))
            .drag_over::<Held>(move |style, _, _, _| style.bg(soft))
            .on_drop(cx.listener(move |board, held: &Held, _, cx| board.move_quill(held.index, index, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |board, _, _, cx| {
                    cx.stop_propagation();
                    board.edit_quill(index, true, cx);
                }),
            )
            .on_click(cx.listener(move |board, _, _, cx| {
                let again = board.tool == Tool::Pen && board.book.read(cx).saved.quill == index;
                board.edit_quill(index, again && board.pop != Some(Pop::Quill), cx);
            }))
    }

    fn edit_quill(&mut self, index: usize, open: bool, cx: &mut Context<Self>) {
        self.book.update(cx, |book, cx| book.set(cx, |saved| saved.quill = index));
        self.choose(Tool::Pen, cx);
        (self.pop, self.mix) = (open.then_some(Pop::Quill), None);
    }

    pub(super) fn pens(&self, saved: &Saved, c: &Colors, cx: &mut Context<Self>) -> Div {
        let plus =
            tool_button("quill-plus", "plus", false, c).tooltip(tip(t("Add pen"), "")).on_click(cx.listener(|board, _, _, cx| board.copy_quill(cx)));
        let quills: Vec<_> = saved
            .quills
            .iter()
            .enumerate()
            .map(|(index, quill)| {
                let button = self.quill(index, quill, saved.quill, c, cx);
                if index != saved.quill {
                    return div().flex_none().child(button);
                }
                let body = self.quill_card(quill, index, saved.quills.len(), c, cx);
                let hover = c.hover;
                let more = div()
                    .id("quill-more")
                    .w(px(14.))
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .tooltip(tip(t("Edit pen"), ""))
                    .child(icon("down", 11., c.low))
                    .on_click(cx.listener(move |board, _, _, cx| board.edit_quill(index, board.pop != Some(Pop::Quill), cx)));
                div().flex().flex_none().child(button).child(self.under(Pop::Quill, more, || body, cx))
            })
            .collect();
        div().flex().flex_none().gap(px(1.)).children(quills).when(saved.quills.len() < MOST, |bar| bar.child(plus))
    }

    pub(super) fn rubber(&self, saved: &Saved, label: impl FnOnce(Stateful<Div>, bool) -> Stateful<Div>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (icon, name) = crate::strips::face("tool.rub");
        let button = tool_button("tool.rub", icon, self.tool == Tool::Rub, c).tooltip(tip(name, "")).on_click(cx.listener(|board, _, _, cx| {
            let again = board.tool == Tool::Rub && board.pop != Some(Pop::Rub);
            board.choose(Tool::Rub, cx);
            board.pop = again.then_some(Pop::Rub);
        }));
        let body = self.rub_card(saved.rub_parts, c, cx);
        self.under(Pop::Rub, label(button, self.tool == Tool::Rub), || body, cx)
    }

    fn dots(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let mut colors: Vec<String> = PALETTE.iter().map(|color| color.to_string()).collect();
        for quill in &self.book.read(cx).saved.quills {
            if !colors.contains(&quill.color) && colors.len() < PALETTE.len() + 4 {
                colors.push(quill.color.clone());
            }
        }
        let dots = colors.into_iter().enumerate().map(|(index, color)| {
            paint_dot(("color", index), color_of(&color, c), false, c)
                .on_click(cx.listener(move |board, _, _, cx| board.restyle(Some(&color), None, cx)))
        });
        let dots: Vec<_> = dots.collect();
        div().flex().gap(px(2.)).children(dots)
    }

    fn rub_card(&self, parts: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let choice = |label: &'static str, value: bool, cx: &mut Context<Self>| {
            crate::ui::widgets::choice(label, parts == value, c).on_click(cx.listener(move |board, _, _, cx| {
                board.pop = None;
                board.book.update(cx, |book, cx| book.set(cx, |saved| saved.rub_parts = value));
            }))
        };
        card(c).p(px(4.)).child(crate::ui::widgets::choices(c).child(choice(t("Whole strokes"), false, cx)).child(choice(
            t("Only what it touches"),
            true,
            cx,
        )))
    }

    pub(super) fn picked_card(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let frame = self.picked_frame().filter(|_| self.drag.is_none())?;
        let act = |id: &'static str, cx: &mut Context<Self>| {
            let command = find(id).expect("command");
            tool_button(id, command.icon, false, c).tooltip(tip(command.name(), "")).on_click(cx.listener(move |board, _, window, cx| {
                board.run(id, window, cx);
            }))
        };
        let strokes = !self.picked.strokes.is_empty();
        let (top, low) = (self.dot([frame.left, frame.top]) - self.area.origin, self.dot([frame.right, frame.bottom]) - self.area.origin);
        let wide = px(if strokes { 460. } else { 170. });
        let left = ((top.x + low.x - wide) / 2.).min(self.area.size.width - wide - px(8.)).max(px(8.));
        let above = top.y - px(66.);
        let high = if above > px(6.) { above } else { (low.y + px(22.)).min(self.area.size.height - px(56.)).max(px(8.)) };
        let bar = card(c)
            .occlude()
            .child(shield())
            .p(px(5.))
            .flex()
            .items_center()
            .gap(px(2.))
            .when(strokes, |bar| bar.child(self.dots(c, cx)).child(split(c)).child(act("pick.read", cx)))
            .when(!self.picked.items.is_empty(), |bar| bar.child(act("pick.front", cx)).child(act("pick.back", cx)).child(act("pick.lock", cx)))
            .child(act("edit.twin", cx))
            .child(act("edit.delete", cx));
        Some(div().absolute().left(left).top(high).w(wide).flex().justify_center().child(bar))
    }
}
