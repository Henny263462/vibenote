use super::settings::Settings;
use super::widgets::{choice, choices, icon, link, quiet_button, small_icon, tip};
use crate::book::book;
use crate::saved::Spelling;
use crate::speller::speller;
use crate::theme::Colors;
use gpui::{Context, Div, Stateful, div, prelude::*, px};
use std::sync::atomic::Ordering;
use vibenote_lang::{t, tf};
use vibenote_spell::{LIST, Listed, name};

type Rule = (&'static str, &'static str, fn(&mut Spelling) -> &mut bool);

const RULES: &[Rule] = &[
    ("Repeated words", "Marks “the the”.", |spelling| &mut spelling.doubles),
    ("Several spaces", "Marks more than one space between words.", |spelling| &mut spelling.spaces),
    ("Capital letter after a sentence", "Knows common abbreviations.", |spelling| &mut spelling.capitals),
    ("Curly quotes", "Turns straight quotes into the right ones for the language while you type. Undo brings the straight ones back.", |spelling| {
        &mut spelling.quotes
    }),
];

fn size(bytes: u64) -> String {
    let text = format!("{:.1} MB", bytes as f64 / 1e6);
    if vibenote_lang::code() == "de" { text.replace('.', ",") } else { text }
}

impl Settings {
    pub(super) fn switch(
        &self,
        id: &'static str,
        on: bool,
        c: &Colors,
        cx: &mut Context<Self>,
        act: impl Fn(bool, &mut Context<Self>) + Clone + 'static,
    ) -> Stateful<Div> {
        let pair = [(t("On"), true), (t("Off"), false)].map(|(label, value)| {
            let act = act.clone();
            choice(label, on == value, c).on_click(cx.listener(move |_, _, _, cx| act(value, cx)))
        });
        choices(c).id(id).children(pair)
    }

    pub(super) fn spelling(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let saved = book(cx).read(cx).saved.clone();
        let set = |value: bool, field: fn(&mut Spelling) -> &mut bool, cx: &mut Context<Self>| {
            book(cx).update(cx, |book, cx| book.set(cx, |saved| *field(&mut saved.spelling) = value))
        };
        let on = self.switch("spell", saved.spelling.on, c, cx, move |value, cx| set(value, |spelling| &mut spelling.on, cx));
        let mut spelling = saved.spelling.clone();
        let rules: Vec<_> = RULES
            .iter()
            .map(|(title, note, field)| {
                let field = *field;
                let now = *field(&mut spelling);
                self.line(t(title), t(note), c, self.switch(title, now, c, cx, move |value, cx| set(value, field, cx)))
            })
            .collect();
        div()
            .child(self.line(t("Check the spelling"), t("Everything is checked on this computer."), c, on))
            .children(rules)
            .child(self.line(t("Own words"), t("Right-click a marked word to add it."), c, div()).border_0().pb(px(6.)))
            .child(self.own(&saved.spelling, c, cx))
            .child(
                self.line(t("Languages"), t("VibeNote finds out the language of every paragraph from the ones that are on."), c, div())
                    .border_0()
                    .border_t_1()
                    .mt(px(16.))
                    .pb(px(4.)),
            )
            .child(self.tongues(c, cx))
    }

    fn tongues(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let shelf = speller(cx);
        let now = shelf.read(cx);
        let active = now.active(&book(cx).read(cx).saved);
        let here: Vec<(String, bool)> =
            now.languages().into_iter().map(|code| (code.to_string(), now.windows.iter().any(|own| own == code))).collect();
        let loading = now.load.as_ref().map(|load| (load.code, load.count.bytes.load(Ordering::Relaxed) * 100 / load.size.max(1)));
        let error = now.error.clone();
        let more: Vec<&'static Listed> = LIST.iter().filter(|listed| !here.iter().any(|(code, _)| code == listed.code)).collect();
        let row = |title: String, note: String, c: &Colors| {
            div().h(px(40.)).flex().items_center().gap(px(10.)).child(icon("language", 15., c.low)).child(
                div().flex_1().min_w_0().flex().items_center().gap(px(9.)).child(title).child(div().text_size(px(12.)).text_color(c.low).child(note)),
            )
        };
        let mut rows: Vec<Div> = Vec::new();
        for (code, windows) in here {
            let note = if windows { t("comes with Windows") } else { t("downloaded") };
            let (own, gone) = (code.clone(), code.clone());
            let switch = [(t("On"), true), (t("Off"), false)].map(|(label, on)| {
                let own = own.clone();
                choice(label, active.contains(&code) == on, c)
                    .on_click(cx.listener(move |_, _, _, cx| speller(cx).update(cx, |speller, cx| speller.switch(&own, on, cx))))
            });
            let away = small_icon(("away", rows.len()), "trash", c)
                .tooltip(tip(t("Remove the dictionary"), ""))
                .on_click(cx.listener(move |_, _, _, cx| speller(cx).update(cx, |speller, cx| speller.remove(&gone, cx))));
            rows.push(
                row(name(&code), note.into(), c).when(!windows, |row| row.child(away)).child(choices(c).id(("tongue", rows.len())).children(switch)),
            );
        }
        for listed in more {
            let busy = loading.filter(|(code, _)| *code == listed.code);
            let get = quiet_button(listed.code, busy.map_or(t("Download").into(), |(_, part)| format!("{part} %")), c)
                .h(px(30.))
                .when(loading.is_some(), |button| button.opacity(0.5))
                .on_click(cx.listener(move |_, _, _, cx| speller(cx).update(cx, |speller, cx| speller.fetch(listed.code, cx))));
            let page = link(("page", rows.len()), size(listed.size()), c)
                .text_size(px(12.))
                .tooltip(tip(t("Source and license"), ""))
                .on_click(move |_, _, cx| cx.open_url(&listed.page()));
            rows.push(row(name(listed.code), String::new(), c).child(page).child(get));
        }
        div()
            .children(error.map(|error| div().py(px(6.)).text_color(c.danger).child(error)))
            .children(rows)
            .child(div().py(px(6.)).text_size(px(12.5)).line_height(px(18.)).text_color(c.low).child(tf(
                "The dictionaries to download come from {} and are under their own free licenses. If Windows has a language, its check is better: add it in the language settings of Windows.",
                &[&"LibreOffice"],
            )))
    }

    fn own(&self, spelling: &Spelling, c: &Colors, cx: &mut Context<Self>) -> Div {
        let words: Vec<_> = spelling
            .own
            .iter()
            .enumerate()
            .map(|(index, word)| {
                let gone = word.clone();
                let hover = c.track;
                div()
                    .id(("own", index))
                    .h(px(28.))
                    .pl(px(10.))
                    .pr(px(7.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(8.))
                    .bg(c.hover)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .text_size(px(13.))
                    .tooltip(tip(t("Remove"), ""))
                    .child(word.clone())
                    .child(icon("x", 12., c.low))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.spelling.own.retain(|word| *word != gone)));
                    }))
            })
            .collect();
        let empty = words.is_empty();
        div().flex().flex_wrap().gap(px(6.)).children(words).when(empty, |list| list.text_color(c.low).child(t("No words yet.")))
    }
}
