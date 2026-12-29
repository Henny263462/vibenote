use super::Board;
use super::strip::Pop;
use crate::theme::Colors;
use crate::tones;
use crate::ui::widgets::{card, icon, tip};
use gpui::{Context, Div, Rgba, Stateful, div, prelude::*, px};
use vibenote_core::markdown::{Style, Tint, What};
use vibenote_lang::t;

pub const INKS: &[&str] = &["", "#e03131", "#e8590c", "#c98a00", "#2f9e44", "#0c8599", "#1971c2", "#6741d9", "#c2255c", "#8d5a3a", "#868e96"];
pub const GLOWS: &[&str] = &["", "#ffd8a8", "#ffc9c9", "#fcc2d7", "#e5c8fb", "#a5d8ff", "#99e9f2", "#b2f2bb", "#ced4da"];

pub fn ink_of(color: &str, c: &Colors) -> Rgba {
    Rgba::try_from(color).map_or(c.text, |color| tones::readable(color, c.dark, c.panel))
}

pub fn glow_of(color: &str, c: &Colors) -> Rgba {
    Rgba::try_from(color).map_or(c.marked, |color| tones::glow(color, c.dark))
}

fn dot(id: (&'static str, usize), on: bool, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    div()
        .id(id)
        .size(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(if on { c.main.into() } else { gpui::transparent_black() })
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

impl Board {
    pub fn tint(&mut self, what: What, color: &str, cx: &mut Context<Self>) {
        let tint = Tint::read(color);
        let style =
            if what == What::Color { Style { color: tint, ..Style::default() } } else { Style { marked: true, glow: tint, ..Style::default() } };
        self.alter_or_start(cx, |buffer| buffer.dress(what, style));
        if what == What::Color && color.is_empty() {
            return;
        }
        let color = color.to_string();
        self.book.update(cx, |book, cx| {
            book.set(cx, |saved| if what == What::Color { saved.ink = color } else { saved.glow = color });
        });
    }

    pub(super) fn tint_again(&mut self, what: What, cx: &mut Context<Self>) {
        let (now, saved) = (self.style_here(), &self.book.read(cx).saved);
        let color = if what == What::Color { saved.ink.clone() } else { saved.glow.clone() };
        let on = if what == What::Color { now.color.is_some() && now.color == Tint::read(&color) } else { now.marked };
        if on {
            return self.alter_or_start(cx, |buffer| buffer.dress(what, Style::default()));
        }
        self.tint(what, &color, cx);
    }

    pub(super) fn tint_field(&self, what: What, now: &Style, c: &Colors, cx: &mut Context<Self>) -> Div {
        let color = what == What::Color;
        let saved = &self.book.read(cx).saved;
        let last = if color { ink_of(&saved.ink, c) } else { Rgba { a: 1., ..glow_of(&saved.glow, c) } };
        let (id, pop) = if color { ("text.color", Pop::Ink) } else { ("text.marker", Pop::Glow) };
        let on = if color { now.color.is_some() } else { now.marked };
        let button = self.button(id, on, c, cx).flex_col().gap(px(1.)).child(div().w(px(16.)).h(px(3.)).rounded_full().bg(last));
        let hover = c.hover;
        let more = div()
            .id(if color { "inks" } else { "glows" })
            .w(px(14.))
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .tooltip(tip(if color { t("Choose a text color") } else { t("Choose a marker color") }, ""))
            .child(icon("down", 11., c.low))
            .on_click(cx.listener(move |board, _, _, cx| {
                board.pop = (board.pop != Some(pop)).then_some(pop);
                cx.notify();
            }));
        let list = if color { INKS } else { GLOWS };
        let marked = |index: usize| if color { now.color == Tint::read(list[index]) } else { now.marked && now.glow == Tint::read(list[index]) };
        let dots: Vec<_> = (0..list.len()).map(|index| (index, marked(index))).collect();
        let dots: Vec<_> = dots
            .into_iter()
            .map(|(index, on)| {
                let face = match color {
                    true => div().text_size(px(16.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(ink_of(list[index], c)).child("A"),
                    false => div().size(px(18.)).rounded(px(5.)).bg(glow_of(list[index], c)),
                };
                dot((id, index), on, c).child(face).on_click(cx.listener(move |board, _, window, cx| {
                    let focus = board.focus.clone();
                    window.focus(&focus, cx);
                    board.pop = None;
                    board.tint(what, list[index], cx);
                }))
            })
            .collect();
        let none = (!color).then(|| {
            dot(("no-glow", 0), false, c).child(icon("x", 14., c.low)).tooltip(tip(t("No highlight"), "")).on_click(cx.listener(
                |board, _, window, cx| {
                    let focus = board.focus.clone();
                    window.focus(&focus, cx);
                    board.pop = None;
                    board.alter_or_start(cx, |buffer| buffer.dress(What::Mark, Style::default()));
                },
            ))
        });
        let body = card(c).p(px(6.)).w(px(if color { 202. } else { 170. })).flex().flex_wrap().gap(px(1.)).children(dots).children(none);
        div().flex().flex_none().child(button).child(self.under(pop, more, || body, cx))
    }
}
