use super::suggest::Hint;
use super::{Board, Said, Tool};
use crate::commands::{find, keys_of, spell};
use crate::pointer::shield;
use crate::theme::{Colors, colors};
use crate::ui::widgets::{card, icon, split, tip, tool_button};
use gpui::{Context, Div, ExternalPaths, Render, SharedString, Stateful, Window, div, prelude::*, px};
use vibenote_core::text::Look;

const MARKS: &[&str] = &["text.bold", "text.italic", "text.under", "text.strike", "text.marker", "text.code", "text.clear"];
const LISTS: &[&str] = &["text.list", "text.numbers", "text.task", "text.quote"];
const THINGS: &[&str] = &["text.link", "insert.file", "insert.table", "insert.math", "insert.callout", "insert.code"];

impl Board {
    fn button(&self, id: &'static str, on: bool, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(command) = find(id) else { return div().id(id) };
        let keys = spell(&keys_of(command, &self.book.read(cx).saved.keys));
        tool_button(id, command.icon, on, c).tooltip(tip(command.title, keys)).on_click(cx.listener(move |board, _, window, cx| {
            let focus = board.focus.clone();
            window.focus(&focus, cx);
            if !board.run(id, window, cx) {
                cx.emit(Said::Run(id));
            }
        }))
    }

    fn top(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let look = self.edit.as_ref().filter(|_| self.is_writing()).map(|edit| edit.buffer.look());
        let starred = self.book.read(cx).saved.desk_now().starred.contains(&self.page.path);
        let panel = self.book.read(cx).saved.panel;
        let on = |id: &str| match id {
            "text.list" => look == Some(Look::Bullet),
            "text.numbers" => look == Some(Look::Number),
            "text.task" => look == Some(Look::Task),
            "text.quote" => look == Some(Look::Quote),
            _ => false,
        };
        let heads = [("text.h1", "H1", 1), ("text.h2", "H2", 2), ("text.h3", "H3", 3)].map(|(id, label, level)| {
            let on = look == Some(Look::Heading(level));
            let (hover, color) = (if on { c.soft } else { c.hover }, if on { c.accent } else { c.mid });
            let keys = find(id).map(|command| spell(&keys_of(command, &self.book.read(cx).saved.keys))).unwrap_or_default();
            div()
                .id(id)
                .size(px(30.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .text_size(px(12.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(color)
                .cursor_pointer()
                .when(on, |button| button.bg(c.soft))
                .hover(move |style| style.bg(hover))
                .tooltip(tip(format!("Überschrift {level}"), keys))
                .child(label)
                .on_click(cx.listener(move |board, _, window, cx| {
                    let focus = board.focus.clone();
                    window.focus(&focus, cx);
                    board.run(id, window, cx);
                }))
        });
        let group = |ids: &'static [&'static str], cx: &mut Context<Self>| ids.iter().map(|id| self.button(id, on(id), c, cx)).collect::<Vec<_>>();
        div()
            .h(px(42.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(1.))
            .px(px(8.))
            .overflow_hidden()
            .border_b_1()
            .border_color(c.line)
            .bg(c.panel)
            .children(heads)
            .child(split(c))
            .children(group(MARKS, cx))
            .child(split(c))
            .children(group(LISTS, cx))
            .child(split(c))
            .children(group(THINGS, cx))
            .child(div().flex_1().min_w(px(12.)))
            .child(self.button("page.star", starred, c, cx))
            .child(self.button("app.panel", panel, c, cx))
            .child(
                tool_button("more", "more", false, c)
                    .on_click(cx.listener(|_, event: &gpui::ClickEvent, _, cx| cx.emit(Said::More(event.position())))),
            )
    }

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
            .tooltip(tip("Auf 100 % zurücksetzen", ""))
            .child(shield())
            .child(format!("{} %", (self.view.zoom * 100.).round()))
            .on_click(cx.listener(|board, _, window, cx| {
                board.run("view.reset", window, cx);
            }))
    }

    fn count(&self, c: &Colors) -> Div {
        let text = self
            .page
            .texts
            .values()
            .map(|text| text.split_whitespace().filter(|word| word.chars().any(char::is_alphanumeric)).count())
            .sum::<usize>();
        let label = if text == 1 { "1 Wort".to_string() } else { format!("{text} Wörter") };
        div().absolute().left(px(18.)).bottom(px(22.)).text_size(px(12.)).text_color(c.low).child(label)
    }
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        self.look_for(cx);
        let canvas = super::canvas::Canvas(cx.entity());
        div()
            .size_full()
            .flex()
            .flex_col()
            .key_context("Board")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(Self::key_up))
            .on_drop(cx.listener(|board, paths: &ExternalPaths, window, cx| {
                let spot = super::mouse::snap(board.spot(window.mouse_position()));
                board.add_files(paths.paths().to_vec(), Some(spot), cx);
            }))
            .child(self.top(&c, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(canvas)
                    .child(self.count(&c))
                    .child(self.chip(&c, cx))
                    .when(!self.is_doc(), |page| page.child(self.dock(&c, cx)))
                    .children(self.hints(&c, cx))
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
