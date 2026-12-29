use super::bars::tool_name;
use super::fit::LABEL_SIZE;
use super::{Board, Said, Tool};
use crate::commands::{find, keys_of, spell};
use crate::pointer::shield;
use crate::strips::{self, COLOR, DIAGRAM, FORMAT, FORMS, Mode, PENS, SPLIT, SPREAD, STYLE};
use crate::theme::Colors;
use crate::ui::widgets::{card, split, tip, tool_button};
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, MouseButton, Stateful, Window, deferred, div, prelude::*, px};
use vibenote_core::markdown::{Align, Lift, Style, What};
use vibenote_core::model::{Paper, Shape};
use vibenote_core::text::Look;
use vibenote_lang::t;

const SHAPES: &[Shape] = &[Shape::Line, Shape::Arrow, Shape::Rect, Shape::Ellipse, Shape::Triangle];

#[derive(Clone, Copy, PartialEq)]
pub enum Pop {
    Style,
    Quill,
    Forms,
    Rub,
    Ink,
    Glow,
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

struct Now {
    look: Option<Look>,
    style: Style,
    align: Option<Align>,
    finger: bool,
    spells: bool,
}

impl Board {
    pub(super) fn button(&self, id: &'static str, on: bool, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        self.face_button(id, find(id).map_or("", |command| command.icon), on, c, cx)
    }

    pub(super) fn face_button(&self, id: &'static str, face: &str, on: bool, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(command) = find(id) else { return div().id(id) };
        let keys = spell(&keys_of(command, &self.book.read(cx).saved.keys));
        let color = if on { c.accent } else { c.mid };
        let label = head(id).map(|(label, _)| div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(color).child(label));
        tool_button(id, if label.is_some() { "" } else { face }, on, c).children(label).tooltip(tip(command.name(), keys)).on_click(cx.listener(
            move |board, _, window, cx| {
                let focus = board.focus.clone();
                window.focus(&focus, cx);
                board.pop = None;
                if !board.run(id, window, cx) {
                    cx.emit(Said::Run(id));
                }
            },
        ))
    }

    fn is_on(&self, id: &str, now: &Now) -> bool {
        let (look, style) = (now.look, now.style);
        match id {
            "spell.on" => now.spells,
            "text.bold" => style.bold,
            "text.italic" => style.italic,
            "text.under" => style.under,
            "text.strike" => style.strike,
            "text.marker" => style.marked,
            "text.code" => style.code,
            "text.raise" => style.lift == Lift::Up,
            "text.lower" => style.lift == Lift::Down,
            "text.comment" => style.note,
            "text.align.left" => now.align == Some(Align::Left),
            "text.align.center" => now.align == Some(Align::Center),
            "text.align.right" => now.align == Some(Align::Right),
            "paper.plain" => self.page.layout.background == Paper::Plain,
            "paper.dots" => self.page.layout.background == Paper::Dots,
            "paper.grid" => self.page.layout.background == Paper::Grid,
            "paper.lines" => self.page.layout.background == Paper::Lines,
            "text.list" => look == Some(Look::Bullet),
            "text.numbers" => look == Some(Look::Number),
            "text.task" => look == Some(Look::Task),
            "text.quote" => look == Some(Look::Quote),
            "tool.finger" => now.finger,
            _ if id.starts_with("guide.") => self.has_guide(id),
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

    fn forms(&self, label: impl FnOnce(Stateful<Div>, bool) -> Stateful<Div>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = if let Tool::Form(_) = self.tool { self.tool } else { Tool::Form(Shape::Rect) };
        let name = if self.tool == now { find(tool_name(now)).map_or("shapes", |command| command.icon) } else { "shapes" };
        let button =
            tool_button("forms", name, self.tool == now, c).tooltip(tip(strips::face(FORMS).1, "")).on_click(cx.listener(move |board, _, _, cx| {
                let pop = (board.pop != Some(Pop::Forms)).then_some(Pop::Forms);
                board.choose(now, cx);
                board.pop = pop;
            }));
        let shapes: Vec<_> = SHAPES.iter().map(|shape| self.button(tool_name(Tool::Form(*shape)), self.tool == Tool::Form(*shape), c, cx)).collect();
        self.under(Pop::Forms, label(button, self.tool == now), || card(c).p(px(4.)).flex().gap(px(2.)).children(shapes), cx)
    }

    fn part(&self, id: &'static str, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (name, title) = strips::face(id);
        tool_button(id, name, false, c)
            .tooltip(tip(title, ""))
            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| cx.emit(Said::Style(event.position(), id))))
    }

    fn suits(&self, id: &str, advanced: bool) -> bool {
        match id {
            "table.advance" => !advanced,
            "table.simple" | "table.fill" | FORMAT | COLOR => advanced,
            _ => true,
        }
    }

    pub(super) fn strip(&self, c: &Colors, window: &Window, cx: &mut Context<Self>) -> Div {
        let saved = self.book.read(cx).saved.clone();
        let strip = self.mode.key();
        let now = Now {
            look: self.edit.as_ref().filter(|_| self.is_writing()).map(|edit| edit.buffer.look()),
            style: self.style_here(),
            align: self.edit.as_ref().filter(|_| self.is_writing()).map(|edit| edit.buffer.aligned()),
            finger: saved.finger,
            spells: saved.spelling.on,
        };
        let advanced = self.mode == Mode::Table && self.here().is_some_and(|(table, _)| table.grid.look.is_some());
        let mut ids = strips::visible(&saved, strip, &strips::items(strip));
        ids.retain(|id| self.suits(id, advanced));
        ids.dedup();
        let fit = self.squeeze(strip, ids, &saved, window);
        let named = |id: &str| strips::label(strip, id).filter(|_| fit.labels);
        let label = |button: Stateful<Div>, id: &str, on: bool| match named(id) {
            Some(text) => button
                .w_auto()
                .px(px(7.))
                .gap(px(6.))
                .child(div().flex_none().text_size(px(LABEL_SIZE)).text_color(if on { c.accent } else { c.text }).child(text)),
            None => button,
        };
        let tools: Vec<AnyElement> = fit
            .shown
            .iter()
            .map(|id| match *id {
                SPLIT => split(c).into_any_element(),
                PENS => self.pens(&saved, c, cx).into_any_element(),
                STYLE => self.style_field(now.look, c, cx).into_any_element(),
                FORMS => self.forms(|button, on| label(button, FORMS, on), c, cx).into_any_element(),
                "tool.rub" => self.rubber(&saved, |button, on| label(button, "tool.rub", on), c, cx).into_any_element(),
                "text.color" => self.tint_field(What::Color, &now.style, c, cx).into_any_element(),
                "text.marker" => self.tint_field(What::Mark, &now.style, c, cx).into_any_element(),
                FORMAT | COLOR | SPREAD | DIAGRAM => label(self.part(id, c, cx), id, false).into_any_element(),
                _ => {
                    let on = self.is_on(id, &now);
                    label(self.button(id, on, c, cx), id, on).into_any_element()
                }
            })
            .collect();
        let rest = fit.rest;
        div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(1.))
            .px(px(8.))
            .bg(c.panel)
            .on_mouse_down(MouseButton::Right, cx.listener(move |_, event: &gpui::MouseDownEvent, _, cx| cx.emit(Said::Strip(event.position, strip))))
            .children(tools)
            .when(!rest.is_empty(), |bar| {
                bar.child(
                    tool_button("rest", "more-right", false, c)
                        .tooltip(tip(t("More tools"), ""))
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| cx.emit(Said::Rest(event.position(), rest.clone())))),
                )
            })
    }
}
