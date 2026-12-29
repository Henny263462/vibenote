use super::widgets::{small_icon, tip};
use super::window::Main;
use crate::deck::{Heard, clock, deck};
use crate::theme::Colors;
use gpui::{Context, Div, Stateful, Subscription, div, prelude::*, px};
use vibenote_lang::t;

impl Main {
    pub(super) fn watch_deck(cx: &mut Context<Self>) -> [Subscription; 2] {
        let deck = deck(cx);
        let seen = cx.observe(&deck, |_, deck, cx| {
            if deck.read(cx).tape.is_some() {
                cx.notify();
            }
        });
        let told = cx.subscribe(&deck, |main, _, heard: &Heard, cx| {
            match heard {
                Heard::Problem(text) => main.say(text.clone(), true, cx),
                Heard::Saved => main.say(t("Recording saved."), false, cx),
            }
            cx.notify();
        });
        [seen, told]
    }

    pub(super) fn tape_chip(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (state, page) = deck(cx).update(cx, |deck, cx| {
            let (file, page) = deck.tape.as_ref().map(|tape| (tape.file.clone(), tape.page.clone()))?;
            Some((deck.state(&file, cx), page))
        })?;
        let crate::deck::State::Taped { at, level, on } = state else { return None };
        let hover = c.hover;
        let light = if on { 0.45 + 0.55 * level.sqrt() } else { 0.3 };
        let dot = div().size(px(9.)).flex_none().rounded_full().bg(c.danger.alpha(light));
        Some(
            div()
                .id("taping")
                .h(px(30.))
                .mx(px(6.))
                .pl(px(11.))
                .pr(px(2.))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(3.))
                .rounded(px(8.))
                .border_1()
                .border_color(c.line)
                .text_size(px(12.5))
                .text_color(c.text)
                .child(dot)
                .child(
                    div()
                        .id("taping-page")
                        .px(px(6.))
                        .rounded(px(5.))
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .child(clock(at))
                        .tooltip(tip(t("Go to the recording"), ""))
                        .on_click(cx.listener(move |main, _, window, cx| drop(main.open(&page, false, window, cx)))),
                )
                .child(
                    small_icon("taping-hold", if on { "pause" } else { "mic" }, c)
                        .tooltip(tip(if on { t("Pause") } else { t("Continue") }, ""))
                        .on_click(|_, _, cx| deck(cx).update(cx, |deck, cx| deck.hold(cx))),
                )
                .child(
                    small_icon("taping-stop", "stop", c)
                        .tooltip(tip(t("Stop the recording"), ""))
                        .on_click(|_, _, cx| deck(cx).update(cx, |deck, cx| deck.stop(cx))),
                ),
        )
    }
}
