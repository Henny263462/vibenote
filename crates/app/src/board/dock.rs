use super::bars::tool_name;
use super::strokes::color_of;
use super::{Board, Tool};
use crate::commands::{find, keys_of, spell};
use crate::pointer::shield;
use crate::saved::Quill;
use crate::theme::Colors;
use crate::ui::widgets::{card, icon, split, tip, tool_button};
use gpui::{Context, Div, Stateful, div, prelude::*, px};
use vibenote_core::model::{Nib, Shape};

pub const PALETTE: &[&str] =
    &["auto", "#6b7280", "#e5484d", "#d9501c", "#f0a020", "#ffd14a", "#2fa866", "#14a3b8", "#2f7de1", "#7a5af8", "#d6409f", "#8d5a3a"];
const FORMS: &[Shape] = &[Shape::Line, Shape::Arrow, Shape::Rect, Shape::Ellipse, Shape::Triangle];

#[derive(Clone, Copy, PartialEq)]
pub enum Pop {
    Quill,
    Forms,
    Rub,
}

impl Board {
    fn tool(&self, tool: Tool, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = tool_name(tool);
        let command = find(id).expect("tool");
        let keys = spell(&keys_of(command, &self.book.read(cx).saved.keys));
        tool_button(id, command.icon, self.tool == tool, c).size(px(34.)).tooltip(tip(command.title, keys)).on_click(cx.listener(
            move |board, _, _, cx| {
                let again = board.tool == tool;
                board.pop = (tool == Tool::Rub && again && board.pop.is_none()).then_some(Pop::Rub);
                board.choose(tool, cx);
            },
        ))
    }

    fn quill(&self, index: usize, quill: &Quill, now: usize, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.tool == Tool::Pen && index == now;
        let hover = if on { c.soft } else { c.hover };
        let name = if quill.nib == Nib::Marker { "marker" } else { "pen" };
        let label = if quill.nib == Nib::Marker { "Textmarker" } else { "Stift" };
        div()
            .id(("quill", index))
            .size(px(34.))
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(3.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(on, |button| button.bg(c.soft))
            .hover(move |style| style.bg(hover))
            .tooltip(tip(label, if on { "nochmal klicken zum Anpassen" } else { "" }))
            .child(icon(name, 16., if on { c.accent } else { c.mid }))
            .child(div().w(px(16.)).h(px(3.)).rounded_full().bg(color_of(&quill.color, c)))
            .on_click(cx.listener(move |board, _, _, cx| {
                let again = board.tool == Tool::Pen && board.book.read(cx).saved.quill == index;
                board.pop = (again && board.pop.is_none()).then_some(Pop::Quill);
                board.book.update(cx, |book, cx| book.set(cx, |saved| saved.quill = index));
                board.choose(Tool::Pen, cx);
            }))
    }

    pub(super) fn dock(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let saved = self.book.read(cx).saved.clone();
        let form = if let Tool::Form(_) = self.tool { self.tool } else { Tool::Form(Shape::Rect) };
        let quills: Vec<_> = saved.quills.iter().enumerate().map(|(index, quill)| self.quill(index, quill, saved.quill, c, cx)).collect();
        let forms = tool_button(
            "forms",
            if matches!(self.tool, Tool::Form(_)) { find(tool_name(form)).map_or("shapes", |command| command.icon) } else { "shapes" },
            self.tool == form,
            c,
        )
        .size(px(34.))
        .tooltip(tip("Formen", ""))
        .on_click(cx.listener(move |board, _, _, cx| {
            board.pop = board.pop.is_none().then_some(Pop::Forms);
            board.choose(form, cx);
        }));
        let plus = tool_button("quill-plus", "plus", false, c).size(px(34.)).tooltip(tip("Stift hinzufügen", "")).on_click(cx.listener(
            |board, _, _, cx| {
                board.book.update(cx, |book, cx| {
                    book.set(cx, |saved| {
                        let new = saved.quills.get(saved.quill).cloned().unwrap_or_default();
                        saved.quills.push(new);
                        saved.quill = saved.quills.len() - 1;
                    });
                });
                board.pop = Some(Pop::Quill);
                board.choose(Tool::Pen, cx);
            },
        ));
        let step = |id: &'static str, name: &'static str, on: bool, title: &'static str, keys: &'static str, cx: &mut Context<Self>| {
            tool_button(id, name, false, c)
                .size(px(34.))
                .when(!on, |button| button.opacity(0.35))
                .tooltip(tip(title, keys))
                .on_click(cx.listener(move |board, _, _, cx| board.undo(name == "undo", cx)))
        };
        let bar = card(c)
            .relative()
            .occlude()
            .p(px(4.))
            .flex()
            .items_center()
            .gap(px(2.))
            .child(shield())
            .child(self.tool(Tool::Point, c, cx))
            .child(split(c))
            .children(quills)
            .when(saved.quills.len() < 8, |bar| bar.child(plus))
            .child(split(c))
            .child(self.tool(Tool::Rub, c, cx))
            .child(self.tool(Tool::Lasso, c, cx))
            .child(forms)
            .child(self.tool(Tool::Hand, c, cx))
            .child(split(c))
            .child(step("dock-undo", "undo", self.can_undo(), "Rückgängig", "Strg Z", cx))
            .child(step("dock-redo", "redo", self.can_redo(), "Wiederholen", "Strg Y", cx));
        let over = match self.pop {
            Some(Pop::Quill) if self.tool == Tool::Pen => {
                Some(self.quill_card(&saved.quills[saved.quill.min(saved.quills.len() - 1)], saved.quills.len() > 1, c, cx))
            }
            Some(Pop::Forms) => {
                Some(card(c).p(px(4.)).flex().gap(px(2.)).children(FORMS.iter().map(|form| self.tool(Tool::Form(*form), c, cx)).collect::<Vec<_>>()))
            }
            Some(Pop::Rub) if self.tool == Tool::Rub => Some(self.rub_card(saved.rub_parts, c, cx)),
            _ if !self.picked.is_empty() => Some(self.picked_card(c, cx)),
            _ => None,
        };
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(16.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .children(over.map(|over| over.relative().occlude().child(shield())))
            .child(bar)
    }

    fn dots(&self, now: Option<&str>, c: &Colors, cx: &mut Context<Self>, pick: fn(&mut Self, &'static str, &mut Context<Self>)) -> Div {
        let dots: Vec<_> = PALETTE
            .iter()
            .enumerate()
            .map(|(index, color)| {
                let on = now == Some(*color);
                div()
                    .id(("color", index))
                    .size(px(24.))
                    .p(px(3.))
                    .rounded_full()
                    .border_2()
                    .border_color(if on { c.main.into() } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .child(div().size_full().rounded_full().bg(color_of(color, c)))
                    .on_click(cx.listener(move |board, _, _, cx| pick(board, color, cx)))
            })
            .collect();
        div().flex().gap(px(2.)).children(dots)
    }

    fn quill_card(&self, quill: &Quill, many: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let marker = quill.nib == Nib::Marker;
        let sizes = if marker { [10., 18., 28., 40.] } else { [1.5, 2.5, 4., 7.] };
        let sizes: Vec<_> = sizes
            .into_iter()
            .enumerate()
            .map(|(index, size)| {
                let on = (quill.width - size).abs() < 0.1;
                let show = if marker { size * 0.5 } else { size * 1.8 };
                tool_button(("size", index), "", on, c)
                    .child(div().absolute().size(px(show)).rounded_full().bg(color_of(&quill.color, c)))
                    .on_click(cx.listener(move |board, _, _, cx| board.set_quill(cx, |quill| quill.width = size)))
            })
            .collect();
        let nib = |id: &'static str, name: &'static str, nib: Nib, width: f32, title: &'static str, cx: &mut Context<Self>| {
            let on = quill.nib == nib;
            tool_button(id, name, on, c).tooltip(tip(title, "")).on_click(cx.listener(move |board, _, _, cx| {
                board.set_quill(cx, |quill| {
                    if quill.nib != nib {
                        (quill.nib, quill.width) = (nib, width);
                    }
                });
            }))
        };
        let row = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(nib("nib-pen", "pen", Nib::Pen, 2.5, "Stift", cx))
            .child(nib("nib-marker", "marker", Nib::Marker, 18., "Textmarker", cx))
            .child(split(c))
            .children(sizes)
            .child(div().flex_1())
            .when(many, |row| {
                row.child(tool_button("quill-less", "trash", false, c).tooltip(tip("Stift entfernen", "")).on_click(cx.listener(
                    |board, _, _, cx| {
                        board.pop = None;
                        board.book.update(cx, |book, cx| {
                            book.set(cx, |saved| {
                                saved.quills.remove(saved.quill);
                                saved.quill = saved.quill.saturating_sub(1);
                            });
                        });
                    },
                )))
            });
        let dots = self.dots(Some(&quill.color), c, cx, |board, color, cx| board.set_quill(cx, |quill| quill.color = color.into()));
        card(c).p(px(8.)).flex().flex_col().gap(px(6.)).child(row).child(dots)
    }

    fn set_quill(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Quill)) {
        self.book.update(cx, |book, cx| {
            book.set(cx, |saved| {
                if let Some(quill) = saved.quills.get_mut(saved.quill) {
                    change(quill);
                }
            });
        });
    }

    fn rub_card(&self, parts: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let choice = |label: &'static str, value: bool, cx: &mut Context<Self>| {
            crate::ui::widgets::choice(label, parts == value, c).on_click(cx.listener(move |board, _, _, cx| {
                board.pop = None;
                board.book.update(cx, |book, cx| book.set(cx, |saved| saved.rub_parts = value));
            }))
        };
        card(c).p(px(4.)).child(crate::ui::widgets::choices(c).child(choice("Ganze Striche", false, cx)).child(choice("Nur Berührtes", true, cx)))
    }

    fn picked_card(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let act = |id: &'static str, cx: &mut Context<Self>| {
            let command = find(id).expect("command");
            tool_button(id, command.icon, false, c).tooltip(tip(command.title, "")).on_click(cx.listener(move |board, _, window, cx| {
                board.run(id, window, cx);
            }))
        };
        let strokes = !self.picked.strokes.is_empty();
        card(c)
            .p(px(5.))
            .flex()
            .items_center()
            .gap(px(2.))
            .when(strokes, |bar| bar.child(self.dots(None, c, cx, |board, color, cx| board.restyle(Some(color), None, cx))).child(split(c)))
            .when(!self.picked.items.is_empty(), |bar| bar.child(act("pick.front", cx)).child(act("pick.back", cx)).child(act("pick.lock", cx)))
            .child(act("edit.twin", cx))
            .child(act("edit.delete", cx))
    }
}
