use super::Ask;
use super::widgets::{card, main_button};
use crate::board::Board;
use crate::theme::colors;
use gpui::{Context, Entity, EventEmitter, FontWeight, SharedString, Window, div, prelude::*, px};
use vibenote_core::page::Version;

pub struct History {
    board: Entity<Board>,
    list: Vec<Version>,
    at: usize,
}

impl EventEmitter<Ask> for History {}

impl History {
    pub fn new(board: Entity<Board>, cx: &mut Context<Self>) -> Self {
        let list = board.update(cx, |board, cx| {
            board.save(cx);
            board.page.versions(&board.vault)
        });
        Self { board, list, at: 0 }
    }

    fn restore(&mut self, cx: &mut Context<Self>) {
        let Some(version) = self.list.get(self.at) else { return };
        self.board.update(cx, |board, cx| board.return_to(version, cx));
        cx.emit(Ask::Close);
    }
}

impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let hover = c.hover;
        let rows: Vec<_> = self
            .list
            .iter()
            .enumerate()
            .map(|(index, version)| {
                let when = version.when.to_zoned(vibenote_core::zone());
                div()
                    .id(("version", index))
                    .px(px(11.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(index == self.at, |row| row.bg(c.hover))
                    .hover(move |style| style.bg(hover))
                    .child(div().text_size(px(13.)).child(when.strftime("%d.%m.%Y").to_string()))
                    .child(div().text_size(px(12.)).line_height(px(16.)).text_color(c.low).child(when.strftime("%H:%M Uhr").to_string()))
                    .on_click(cx.listener(move |history, _, _, cx| {
                        history.at = index;
                        cx.notify();
                    }))
            })
            .collect();
        let text = self.list.get(self.at).map(|version| version.plain()).unwrap_or_default();
        let empty = self.list.is_empty();
        card(&c)
            .w(px(820.))
            .h(px(560.))
            .flex()
            .overflow_hidden()
            .child(
                div()
                    .w(px(200.))
                    .h_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(c.line)
                    .child(div().p(px(16.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Versionen"))
                    .child(div().id("versions").flex_1().min_h_0().px(px(8.)).pb(px(8.)).overflow_y_scroll().children(rows)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(div().id("old").flex_1().min_h_0().p(px(20.)).overflow_y_scroll().text_size(px(13.5)).line_height(px(21.)).child(
                        if empty {
                            SharedString::from("VibeNote merkt sich beim Schreiben regelmäßig alte Fassungen. Für diese Seite gibt es noch keine.")
                        } else {
                            text.into()
                        },
                    ))
                    .when(!empty, |side| {
                        side.child(
                            div().p(px(14.)).flex().justify_end().border_t_1().border_color(c.line).child(
                                main_button("return", "Diese Fassung wiederherstellen", &c)
                                    .on_click(cx.listener(|history, _, _, cx| history.restore(cx))),
                            ),
                        )
                    }),
            )
    }
}
