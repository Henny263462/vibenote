use super::Ask;
use super::widgets::{card, icon, quiet_button, small_icon, tip};
use crate::book::book;
use crate::theme::colors;
use gpui::{Context, EventEmitter, FontWeight, SharedString, Window, div, prelude::*, px};
use vibenote_core::vault::Gone;
use vibenote_lang::{t, tf};

pub struct Trash {
    gone: Vec<Gone>,
    sure: bool,
}

impl EventEmitter<Ask> for Trash {}

impl Trash {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { gone: book(cx).read(cx).vault.as_ref().map(|vault| vault.trash()).unwrap_or_default(), sure: false }
    }

    fn restore(&mut self, index: usize, cx: &mut Context<Self>) {
        let gone = self.gone[index].clone();
        if let Some(path) = book(cx).update(cx, |book, cx| book.change(cx, |vault| vault.restore(&gone))) {
            self.gone.remove(index);
            if book(cx).read(cx).tree.find(&path).is_some_and(|node| node.form != vibenote_core::vault::Form::Folder) {
                cx.emit(Ask::Open(path, false));
            }
            cx.notify();
        }
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.sure, true) {
            return cx.notify();
        }
        let all = std::mem::take(&mut self.gone);
        book(cx).update(cx, |book, cx| book.change(cx, |vault| all.iter().try_for_each(|gone| vault.purge(gone))));
        self.sure = false;
        cx.notify();
    }
}

impl Render for Trash {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let hover = c.hover;
        let rows: Vec<_> = self
            .gone
            .iter()
            .enumerate()
            .map(|(index, gone)| {
                let (folder, _) = vibenote_core::vault::split(&gone.path);
                let when = gone.when.to_zoned(vibenote_core::zone()).strftime(t("%Y-%m-%d %H:%M")).to_string();
                let from = if folder.is_empty() { when } else { tf("{}, from {}", &[&when, &folder]) };
                div()
                    .id(("gone", index))
                    .px(px(12.))
                    .py(px(7.))
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .rounded(px(8.))
                    .hover(move |style| style.bg(hover))
                    .child(icon("page", 16., c.low))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div().truncate().text_size(px(13.5)).child(SharedString::from(vibenote_core::vault::title(&gone.path).to_string())),
                            )
                            .child(div().truncate().text_size(px(12.)).line_height(px(16.)).text_color(c.low).child(from)),
                    )
                    .child(
                        small_icon(("back", index), "undo", &c)
                            .tooltip(tip(t("Restore"), ""))
                            .on_click(cx.listener(move |trash, _, _, cx| trash.restore(index, cx))),
                    )
            })
            .collect();
        let empty = rows.is_empty();
        card(&c)
            .w(px(560.))
            .h(px(460.))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(54.))
                    .pl(px(20.))
                    .pr(px(12.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(div().flex_1().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(t("Trash")))
                    .when(!empty, |head| {
                        let label = if self.sure { t("Really delete for good?") } else { t("Empty") };
                        head.child(
                            quiet_button("clear", label, &c)
                                .h(px(30.))
                                .text_size(px(12.5))
                                .when(self.sure, |button| button.text_color(c.danger))
                                .on_click(cx.listener(|trash, _, _, cx| trash.clear(cx))),
                        )
                    }),
            )
            .child(
                div()
                    .id("gone")
                    .flex_1()
                    .min_h_0()
                    .px(px(8.))
                    .pb(px(8.))
                    .overflow_y_scroll()
                    .when(empty, |list| list.child(div().p(px(12.)).text_size(px(13.)).text_color(c.low).child(t("The trash is empty."))))
                    .children(rows),
            )
    }
}
