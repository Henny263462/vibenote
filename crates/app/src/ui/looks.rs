use super::settings::Settings;
use super::widgets::{choice, choices, tip};
use crate::book::book;
use crate::saved::{Look, Saved};
use crate::theme::{self, Colors};
use crate::tones::{ACCENTS, TONES};
use gpui::{Context, Div, Rgba, Stateful, div, prelude::*, px};
use vibenote_core::model::Paper;
use vibenote_lang::{LANGUAGES, t};

impl Settings {
    fn pick(&self, button: Stateful<Div>, cx: &mut Context<Self>, change: impl Fn(&mut Saved) + 'static) -> Stateful<Div> {
        button.on_click(cx.listener(move |_, _, window, cx| {
            book(cx).update(cx, |book, cx| book.set(cx, &change));
            theme::apply(window, cx);
        }))
    }

    pub(super) fn look(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let saved = book(cx).read(cx).saved.clone();
        let looks = [(t("Like Windows"), Look::System), (t("Dark"), Look::Dark), (t("Light"), Look::Light)]
            .map(|(label, look)| self.pick(choice(label, saved.look == look, c), cx, move |saved| saved.look = look));
        let sizes = [(t("Small"), 0.9), (t("Normal"), 1.), (t("Large"), 1.12), (t("Very large"), 1.27)]
            .map(|(label, size)| self.pick(choice(label, (saved.letters - size).abs() < 0.01, c), cx, move |saved| saved.letters = size));
        let papers = [(t("Blank"), Paper::Plain), (t("Dots"), Paper::Dots), (t("Squares"), Paper::Grid), (t("Lines"), Paper::Lines)]
            .map(|(label, paper)| self.pick(choice(label, saved.paper == paper, c), cx, move |saved| saved.paper = paper));
        let accents: Vec<_> = ACCENTS
            .iter()
            .map(|(color, name)| {
                let on = saved.accent == *color;
                let fill = Rgba::try_from(*color).unwrap_or(c.main);
                let dot = div()
                    .id(*color)
                    .size(px(28.))
                    .p(px(3.))
                    .rounded_full()
                    .border_2()
                    .border_color(if on { fill.into() } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .child(div().size_full().rounded_full().bg(fill))
                    .tooltip(tip(t(name), ""));
                self.pick(dot, cx, move |saved| saved.accent = color.to_string())
            })
            .collect();
        let tones: Vec<_> = TONES
            .iter()
            .map(|tone| {
                let on = saved.tone == tone.name;
                let (back, front) = if c.dark { (0x181a1d, 0x2b2f33) } else { (0xf3f3f3, 0xffffff) };
                let plate = div()
                    .id(tone.name)
                    .w(px(86.))
                    .p(px(3.))
                    .rounded(px(10.))
                    .border_2()
                    .border_color(if on { c.main.into() } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .child(
                        div()
                            .h(px(44.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(c.line)
                            .bg(tone.apply(gpui::rgb(back), c.dark))
                            .flex()
                            .items_end()
                            .justify_end()
                            .overflow_hidden()
                            .child(div().w(px(56.)).h(px(32.)).rounded_tl(px(6.)).bg(tone.apply(gpui::rgb(front), c.dark))),
                    )
                    .child(div().pt(px(4.)).text_center().text_size(px(12.)).text_color(if on { c.text } else { c.mid }).child(t(tone.name)));
                self.pick(plate, cx, move |saved| saved.tone = tone.name.into())
            })
            .collect();
        let own = self.speech(choice(t("Like Windows"), saved.language.is_none(), c), None, cx);
        let spoken: Vec<_> = LANGUAGES
            .iter()
            .map(|language| self.speech(choice(language.name, saved.language.as_deref() == Some(language.code), c), Some(language.code), cx))
            .collect();
        div()
            .child(self.line(t("Language"), "", c, choices(c).child(own).children(spoken)))
            .child(self.line(t("Brightness"), "", c, choices(c).children(looks)))
            .child(self.line(t("Accent color"), "", c, div().flex().gap(px(2.)).children(accents)))
            .child(self.line(t("Background"), "", c, div()).border_0().pb(px(4.)))
            .child(div().flex().flex_wrap().gap(px(6.)).pb(px(13.)).border_b_1().border_color(c.line).children(tones))
            .child(self.line(t("Text size"), "", c, choices(c).children(sizes)))
            .child(self.line(t("Paper for new pages"), t("You can change it on every page."), c, choices(c).children(papers)))
    }

    fn speech(&self, button: Stateful<Div>, code: Option<&'static str>, cx: &mut Context<Self>) -> Stateful<Div> {
        self.pick(button, cx, move |saved| {
            saved.language = code.map(String::from);
            vibenote_lang::choose(code);
        })
    }
}
