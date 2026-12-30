use super::suggest::Hint;
use super::{Board, Tool};
use crate::pointer::shield;
use crate::theme::{Colors, colors};
use crate::ui::widgets::{card, icon, tip};
use gpui::{Context, Div, ExternalPaths, Render, SharedString, Stateful, Window, div, prelude::*, px};
use std::hash::{DefaultHasher, Hash, Hasher};
use vibenote_core::markdown::plain;
use vibenote_lang::{many, t};

impl Board {
    fn hints(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let suggest = self.suggest.as_ref()?;
        let (at, under) = self.low_caret()?;
        let at = at - self.area.origin;
        let row = |(index, hint): (usize, &Hint)| {
            let on = index == suggest.at;
            div()
                .id(("hint", index))
                .h(px(30.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(9.))
                .rounded(px(7.))
                .cursor_pointer()
                .when(on, |row| row.bg(c.hover))
                .child(icon(hint.icon, 15., if on { c.accent } else { c.low }))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(hint.title.clone())))
                .child(div().max_w(px(110.)).truncate().text_size(px(12.)).text_color(c.low).child(SharedString::from(hint.note.clone())))
                .on_mouse_move(cx.listener(move |board, _, _, cx| {
                    if let Some(suggest) = board.suggest.as_mut().filter(|suggest| suggest.at != index) {
                        suggest.at = index;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |board, _, _, cx| {
                        cx.stop_propagation();
                        board.accept(index, cx);
                    }),
                )
        };
        let rows: Vec<_> = suggest.list.iter().enumerate().map(row).collect();
        let left = at.x.min(self.area.size.width - px(320.)).max(px(8.));
        let list = card(c).relative().occlude().child(shield()).p(px(5.)).w(px(310.)).text_size(px(13.)).children(rows);
        let place = div().absolute().left(left);
        Some(if under { place.top(at.y).child(list) } else { place.bottom(self.area.size.height - at.y).child(list) })
    }

    fn chip(&self, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let hover = c.hover;
        card(c)
            .id("zoom")
            .absolute()
            .right(px(16.))
            .bottom(px(18.))
            .h(px(30.))
            .px(px(11.))
            .flex()
            .items_center()
            .rounded(px(9.))
            .shadow_sm()
            .occlude()
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(c.mid)
            .hover(move |style| style.bg(hover))
            .tooltip(tip(t("Reset to 100 %"), ""))
            .child(shield())
            .child(self.count(c))
            .child(format!("{} %", (self.view.zoom * 100.).round()))
            .on_click(cx.listener(|board, _, window, cx| {
                board.run("view.reset", window, cx);
            }))
    }

    fn count(&self, c: &Colors) -> Div {
        let mut hasher = DefaultHasher::new();
        self.page.texts.values().for_each(|text| text.hash(&mut hasher));
        let key = hasher.finish();
        if self.counted.get().0 != key {
            let words = |text: &str| plain(text).split_whitespace().filter(|word| word.chars().any(char::is_alphanumeric)).count();
            self.counted.set((key, self.page.texts.values().map(|text| words(text)).sum()));
        }
        let label = many(self.counted.get().1, "1 word", "{} words");
        div().pr(px(10.)).mr(px(10.)).border_r_1().border_color(c.line).text_color(c.low).child(label)
    }
}

impl Render for Board {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        self.look_for(cx);
        self.leave_table();
        self.look_over(cx);
        let slim = self.book.read(cx).saved.slim;
        let canvas = super::canvas::Canvas(cx.entity());
        let shows = self.show.is_some();
        let shell = div()
            .size_full()
            .flex()
            .flex_col()
            .key_context("Board")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(Self::key_up));
        if shows {
            return shell.child(div().relative().flex_1().min_h_0().overflow_hidden().child(canvas).children(self.show_bar(&c, cx)));
        }
        shell
            .on_drop(cx.listener(|board, paths: &ExternalPaths, window, cx| {
                let spot = board.free_place(window.mouse_position());
                board.add_files(paths.paths().to_vec(), Some(spot), cx);
            }))
            .child(self.tabs(&c, cx))
            .when(!slim, |shell| shell.child(self.strip(&c, window, cx)))
            .child(div().h(px(1.)).flex_none().bg(c.line))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(canvas)
                    .child(self.chip(&c, cx))
                    .children(self.crowd(&c, cx))
                    .children(self.picked_card(&c, cx))
                    .children(self.hints(&c, cx))
                    .children(self.maker_card(&c, window, cx))
                    .children(self.chart_card(&c, window, cx))
                    .children(self.find_bar(&c, cx)),
            )
    }
}

pub fn tool_name(tool: Tool) -> &'static str {
    use vibenote_core::model::Shape;
    match tool {
        Tool::Point => "tool.point",
        Tool::Pen => "tool.pen",
        Tool::Rub => "tool.rub",
        Tool::Lasso => "tool.lasso",
        Tool::Hand => "tool.hand",
        Tool::Form(Shape::Line) => "tool.line",
        Tool::Form(Shape::Arrow) => "tool.arrow",
        Tool::Form(Shape::Ellipse) => "tool.ellipse",
        Tool::Form(Shape::Triangle) => "tool.triangle",
        Tool::Form(_) => "tool.rect",
    }
}
