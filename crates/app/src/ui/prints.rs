use super::settings::Settings;
use super::widgets::{choice, choices};
use crate::book::book;
use crate::theme::{Colors, FONT};
use gpui::{Context, Div, SharedString, Stateful, div, prelude::*, px};
use vibenote_core::vault::Print;
use vibenote_lang::t;

const USUAL: &[&str] = &[
    "Segoe UI",
    "Aptos",
    "Calibri",
    "Arial",
    "Verdana",
    "Georgia",
    "Cambria",
    "Garamond",
    "Times New Roman",
    "Segoe Print",
    "Comic Sans MS",
    "OpenDyslexic",
    "Consolas",
];

impl Settings {
    fn press(&self, button: Stateful<Div>, cx: &mut Context<Self>, change: impl Fn(&mut Print) + 'static) -> Stateful<Div> {
        button.on_click(cx.listener(move |_, _, _, cx| {
            book(cx).update(cx, |book, cx| {
                let mut print = book.print.clone();
                change(&mut print);
                book.change(cx, |vault| vault.set_print(&print));
            });
        }))
    }

    pub(super) fn prints(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let book = book(cx).read(cx);
        if book.vault.is_none() {
            return div().pt(px(6.)).text_color(c.mid).child(t("Open a notebook first."));
        }
        let print = book.print.clone();
        let app = self.press(choice(t("As in the app"), print.size.is_none(), c), cx, |print| print.size = None);
        let sizes = [(t("Small"), 0.9), (t("Normal"), 1.), (t("Large"), 1.12), (t("Very large"), 1.27)]
            .map(|(label, size)| self.press(choice(label, print.size == Some(size), c), cx, move |print| print.size = Some(size)));
        let mut names = cx.text_system().all_font_names();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names.retain(|name| !name.starts_with(['@', '.']) && !name.starts_with("Inter Variable") && !name.starts_with("VibeNote"));
        let own = print.font.clone();
        names.retain(|name| self.every || USUAL.contains(&name.as_str()) || own.as_ref() == Some(name));
        if !self.every {
            names.sort_by_key(|name| USUAL.iter().position(|usual| usual == name));
        }
        let first = self.sample("Inter", FONT.into(), own.is_none(), c);
        let mut fonts = vec![self.press(first, cx, |print| print.font = None)];
        for name in names {
            let sample = self.sample(&name, name.clone().into(), own.as_ref() == Some(&name), c);
            fonts.push(self.press(sample, cx, move |print| print.font = Some(name.clone())));
        }
        let more = choice(if self.every { t("Fewer fonts") } else { t("All fonts") }, false, c).on_click(cx.listener(|settings, _, _, cx| {
            settings.every = !settings.every;
            cx.notify();
        }));
        div()
            .child(self.line(t("Text size"), "", c, choices(c).child(app).children(sizes)))
            .child(
                self.line(t("Font"), t("For the pages of this notebook. Code and the rest of the app stay as they are."), c, choices(c).child(more))
                    .border_0(),
            )
            .child(div().flex().flex_wrap().gap(px(8.)).pb(px(13.)).children(fonts))
    }

    fn sample(&self, name: &str, font: SharedString, on: bool, c: &Colors) -> Stateful<Div> {
        let hover = c.hover;
        div()
            .id(SharedString::from(name.to_string()))
            .w(px(200.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(9.))
            .border_1()
            .border_color(if on { c.main } else { c.line })
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(div().font_family(font).text_size(px(18.)).line_height(px(26.)).truncate().child("Aa Bb Cc 123"))
            .child(div().text_size(px(12.)).text_color(if on { c.text } else { c.low }).truncate().child(name.to_string()))
    }
}
