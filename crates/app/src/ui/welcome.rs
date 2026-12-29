use super::Ask;
use super::widgets::{icon, link, logo, main_button, quiet_button};
use crate::book::book;
use crate::theme::colors;
use gpui::{Context, EventEmitter, FontWeight, PathPromptOptions, SharedString, Subscription, Window, div, prelude::*, px};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use vibenote_lang::{t, tf};

pub struct Welcome {
    _shelf: Subscription,
}

impl EventEmitter<Ask> for Welcome {}

fn home() -> PathBuf {
    dirs::document_dir().unwrap_or_default().join("VibeNote")
}

impl Welcome {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let shelf = book(cx);
        Self { _shelf: cx.observe(&shelf, |_, _, cx| cx.notify()) }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let root = home();
        book(cx).update(cx, |book, cx| if root.is_dir() { book.open(&root, cx) } else { book.create(&root, "VibeNote", cx) });
    }

    fn import(&mut self, cx: &mut Context<Self>) {
        self.start(cx);
        cx.emit(Ask::Run("app.import"));
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t("Open").into()) };
        let asked = cx.prompt_for_paths(options);
        cx.spawn(async move |_, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            cx.update(|cx| book(cx).update(cx, |book, cx| book.open(&path, cx)));
        })
        .detach();
    }
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let hover = c.hover;
        let books: Vec<_> = book(cx)
            .read(cx)
            .saved
            .books
            .iter()
            .filter(|path| path.is_dir())
            .take(5)
            .cloned()
            .enumerate()
            .map(|(index, path)| {
                let name = SharedString::from(path.file_name().unwrap_or_default().to_string_lossy().into_owned());
                let place = path.parent().unwrap_or(&path).display().to_string();
                div()
                    .id(("book", index))
                    .h(px(46.))
                    .px(px(13.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(icon("book", 17., c.accent))
                    .child(div().font_weight(FontWeight::MEDIUM).child(name))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.)).text_color(c.low).child(place))
                    .on_click(cx.listener(move |_, _, _, cx| book(cx).update(cx, |book, cx| book.open(&path, cx))))
            })
            .collect();
        let exists = home().is_dir();
        if let Some((count, all)) = book(cx).read(cx).progress.as_ref().filter(|_| book(cx).read(cx).opening.is_some()) {
            window.request_animation_frame();
            let count = count.load(Ordering::Relaxed);
            let text = div().pt(px(20.)).text_color(c.mid).child(tf("Turning old pages into Markdown files: {} of {}", &[&count, all]));
            return div().flex_1().flex().flex_col().items_center().justify_center().child(logo(62., cx)).child(text);
        }
        div().flex_1().flex().items_center().justify_center().child(
            div()
                .w(px(440.))
                .pb(px(60.))
                .flex()
                .flex_col()
                .child(div().flex().justify_center().child(logo(62., cx)))
                .child(
                    div().pt(px(20.)).flex().justify_center().text_size(px(25.)).line_height(px(32.)).font_weight(FontWeight::BOLD).child("VibeNote"),
                )
                .child(div().pt(px(5.)).pb(px(26.)).flex().justify_center().text_color(c.mid).child(t("Your notebook: a folder with plain files.")))
                .child(
                    main_button("start", if exists { t("Open my notebook") } else { t("Create a new notebook") }, &c)
                        .on_click(cx.listener(|welcome, _, _, cx| welcome.start(cx))),
                )
                .child(div().h(px(9.)))
                .child(
                    quiet_button("choose", t("Open a folder, also from Obsidian or Blatt"), &c)
                        .on_click(cx.listener(|welcome, _, _, cx| welcome.choose(cx))),
                )
                .child(
                    div().pt(px(16.)).flex().justify_center().child(
                        link("import", t("Import from Obsidian or OneNote"), &c).on_click(cx.listener(|welcome, _, _, cx| welcome.import(cx))),
                    ),
                )
                .when(!books.is_empty(), |page| {
                    page.child(div().pt(px(24.)).pb(px(5.)).px(px(13.)).child(super::widgets::heading(t("Recent"), &c))).children(books)
                }),
        )
    }
}
