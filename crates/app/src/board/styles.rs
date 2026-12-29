use super::Board;
use super::fit::STYLE_WIDE;
use super::strip::Pop;
use crate::commands::{find, keys_of, spell};
use crate::theme::Colors;
use crate::ui::widgets::{card, icon};
use gpui::{Context, Div, FontWeight, div, prelude::*, px};
use vibenote_core::markdown::{Style, pieces};
use vibenote_core::text::Look;

const STYLES: &[(&str, Look, f32)] = &[
    ("text.plain", Look::Text, 14.),
    ("text.h1", Look::Heading(1), 22.),
    ("text.h2", Look::Heading(2), 18.5),
    ("text.h3", Look::Heading(3), 16.),
    ("text.h4", Look::Heading(4), 14.),
    ("text.quote", Look::Quote, 14.),
];

impl Board {
    pub(super) fn style_here(&self) -> Style {
        let Some(edit) = self.edit.as_ref().filter(|_| self.is_writing()) else { return Style::default() };
        let buffer = &edit.buffer;
        let line = buffer.line(buffer.head);
        let at = buffer.head - line.start;
        let pieces = pieces(&buffer.text[line]);
        pieces.iter().find(|piece| piece.range.start < at && at <= piece.range.end).map_or(Style::default(), |piece| piece.style)
    }

    pub(super) fn style_field(&self, look: Option<Look>, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = STYLES.iter().find(|(_, own, _)| look == Some(*own)).unwrap_or(&STYLES[0]).0;
        let hover = c.hover;
        let field = div()
            .id("style")
            .w(px(STYLE_WIDE))
            .h(px(30.))
            .pl(px(10.))
            .pr(px(7.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(c.line)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .text_size(px(13.))
            .child(div().flex_1().min_w_0().truncate().child(find(now).map_or("", |command| command.name())))
            .child(icon("down", 13., c.low))
            .on_click(cx.listener(|board, _, _, cx| {
                board.pop = (board.pop != Some(Pop::Style)).then_some(Pop::Style);
                cx.notify();
            }));
        let keys = self.book.read(cx).saved.keys.clone();
        let rows: Vec<_> = STYLES
            .iter()
            .filter_map(|(id, own, size)| {
                let command = find(id)?;
                let row = div()
                    .id(*id)
                    .h(px(18. + size * 1.15))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(*id == now, |row| row.bg(c.soft))
                    .hover(move |style| style.bg(hover))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(*size))
                            .when(matches!(own, Look::Heading(_)), |text| text.font_weight(FontWeight::SEMIBOLD))
                            .when(*own == Look::Quote, |text| text.text_color(c.mid).border_l_2().border_color(c.track).pl(px(8.)))
                            .child(command.name()),
                    )
                    .child(div().text_size(px(11.5)).text_color(c.low).child(spell(&keys_of(command, &keys))))
                    .on_click(cx.listener(move |board, _, window, cx| {
                        let focus = board.focus.clone();
                        window.focus(&focus, cx);
                        board.pop = None;
                        board.run(id, window, cx);
                    }));
                Some(row)
            })
            .collect();
        let list = card(c).p(px(5.)).w(px(270.)).flex().flex_col().gap(px(1.)).children(rows);
        self.under(Pop::Style, field, || list, cx)
    }
}
