use super::Ask;
use super::widgets::{card, icon, main_button, quiet_button};
use crate::book::book;
use crate::bring::{From, told};
use crate::theme::{Colors, colors};
use gpui::{Context, Div, EventEmitter, FontWeight, PathPromptOptions, SharedString, Subscription, Task, Window, div, prelude::*, px};
use std::path::PathBuf;
use std::time::Duration;
use vibenote_import::{Report, backup};

const SHOWN: usize = 60;

pub struct Import {
    backup: Option<PathBuf>,
    _shelf: Subscription,
    _beat: Task<()>,
}

impl EventEmitter<Ask> for Import {}

impl Import {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let shelf = book(cx);
        let beat = cx.spawn(async move |this, cx| {
            while this.update(cx, |_, cx| cx.notify()).is_ok() {
                cx.background_executor().timer(Duration::from_millis(200)).await;
            }
        });
        Self { backup: backup(), _shelf: cx.observe(&shelf, |_, _, cx| cx.notify()), _beat: beat }
    }

    fn choose(&mut self, files: bool, multiple: bool, build: fn(Vec<PathBuf>) -> Option<From>, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files, directories: !files, multiple, prompt: Some("Importieren".into()) };
        let asked = cx.prompt_for_paths(options);
        cx.spawn(async move |_, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            if let Some(from) = build(paths) {
                cx.update(|cx| book(cx).update(cx, |book, cx| book.bring(from, cx)));
            }
        })
        .detach();
    }

    fn again(&mut self, cx: &mut Context<Self>) {
        book(cx).update(cx, |book, cx| {
            book.job = None;
            cx.notify();
        });
    }

    fn show(&mut self, cx: &mut Context<Self>) {
        let home = book(cx).read(cx).job.as_ref().and_then(|job| job.done.as_ref()?.as_ref().ok()).map(|report| report.home.clone());
        let tree = book(cx).read(cx).tree.clone();
        let first = home.and_then(|home| tree.find(&home)?.pages().first().map(|page| page.path.clone()));
        self.again(cx);
        cx.emit(first.map_or(Ask::Close, |path| Ask::Open(path, true)));
    }

    fn sources(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let small = |id: &'static str, label: &'static str| quiet_button(id, label, c).h(px(34.)).text_size(px(13.));
        let vault = small("vault", "Vault wählen")
            .on_click(cx.listener(|import, _, _, cx| import.choose(false, false, |paths| paths.into_iter().next().map(From::Obsidian), cx)));
        let files = small("files", "Dateien wählen")
            .on_click(cx.listener(|import, _, _, cx| import.choose(true, true, |paths| Some(From::OneNote(paths)), cx)));
        let folder = small("folder", "Ordner wählen")
            .on_click(cx.listener(|import, _, _, cx| import.choose(false, true, |paths| Some(From::OneNote(paths)), cx)));
        let saved = self.backup.clone().map(|path| {
            small("backup", "Sicherung dieses PCs")
                .on_click(cx.listener(move |_, _, _, cx| book(cx).update(cx, |book, cx| book.bring(From::OneNote(vec![path.clone()]), cx))))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().pb(px(4.)).text_color(c.mid).child("VibeNote kopiert deine Notizen hierher. Das Original bleibt unverändert."))
            .child(source("folder", "Obsidian", "Seiten, Ordner, Anhänge, Canvas und Lesezeichen.", c).child(buttons().child(vault)))
            .child(
                source("book", "OneNote", "Text, Handschrift, Bilder, Dateien, Tabellen und Formeln.", c)
                    .child(note(
                        "In OneNote für Windows: Datei, Exportieren, Notizbuch, OneNote-Paket (.onepkg). Einzelne Abschnitte (.one) gehen auch.",
                        c,
                    ))
                    .child(buttons().child(files).child(folder).children(saved)),
            )
    }

    fn running(&self, count: usize, c: &Colors) -> Div {
        div()
            .h(px(170.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .child(icon("import", 30., c.main))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Wird importiert"))
            .child(div().text_size(px(13.)).text_color(c.mid).child(match count {
                0 => SharedString::from("Dateien werden gelesen"),
                count => SharedString::from(format!("{count} Seiten und Dateien bisher")),
            }))
            .child(div().text_size(px(12.5)).text_color(c.low).child("Du kannst dieses Fenster schließen und weiterschreiben."))
    }

    fn ready(&self, done: &Result<Report, String>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (name, tint, head, text) = match done {
            Ok(report) => ("check", c.main, told(report), format!("Du findest alles im Ordner „{}“.", report.home)),
            Err(error) => ("warn", c.danger, "Das hat nicht geklappt".to_string(), error.clone()),
        };
        let problems = done.as_ref().map(|report| report.problems.clone()).unwrap_or_default();
        let more = problems.len().saturating_sub(SHOWN);
        let again = quiet_button("again", "Weiteres importieren", c).on_click(cx.listener(|import, _, _, cx| import.again(cx)));
        let open = main_button("open", "Ansehen", c).on_click(cx.listener(|import, _, _, cx| import.show(cx)));
        div()
            .flex()
            .flex_col()
            .child(
                div().py(px(6.)).flex().gap(px(13.)).child(div().pt(px(2.)).child(icon(name, 20., tint))).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(head))
                        .child(div().pt(px(2.)).text_color(c.mid).child(text)),
                ),
            )
            .when(!problems.is_empty(), |page| {
                let rows = problems.into_iter().take(SHOWN).map(|line| div().py(px(2.)).child(line));
                page.child(div().pt(px(14.)).pb(px(5.)).child(super::widgets::heading("Nicht übernommen", c))).child(
                    div()
                        .id("problems")
                        .max_h(px(150.))
                        .p(px(11.))
                        .rounded(px(9.))
                        .bg(c.bg)
                        .overflow_y_scroll()
                        .text_size(px(12.5))
                        .text_color(c.mid)
                        .children(rows)
                        .when(more > 0, |list| list.child(format!("und {more} weitere"))),
                )
            })
            .child(div().pt(px(20.)).flex().justify_end().gap(px(9.)).child(again).when(done.is_ok(), |row| row.child(open)))
    }
}

fn source(name: &str, title: &'static str, text: &'static str, c: &Colors) -> Div {
    let head = div().flex().items_center().gap(px(10.)).child(icon(name, 17., c.accent)).child(div().font_weight(FontWeight::SEMIBOLD).child(title));
    div()
        .p(px(16.))
        .rounded(px(11.))
        .border_1()
        .border_color(c.line)
        .child(head)
        .child(div().pt(px(5.)).text_size(px(13.)).text_color(c.mid).child(text))
}

fn note(text: &'static str, c: &Colors) -> Div {
    div().pt(px(5.)).text_size(px(12.5)).line_height(px(18.)).text_color(c.low).child(text)
}

fn buttons() -> Div {
    div().pt(px(13.)).flex().flex_wrap().gap(px(8.))
}

impl Render for Import {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let state = book(cx).read(cx).job.as_ref().map(|job| (job.count.get(), job.done.clone()));
        let body = match &state {
            None => self.sources(&c, cx),
            Some((count, None)) => self.running(*count, &c),
            Some((_, Some(done))) => self.ready(done, &c, cx),
        };
        card(&c).w(px(560.)).p(px(20.)).child(div().pb(px(10.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Importieren")).child(body)
    }
}
