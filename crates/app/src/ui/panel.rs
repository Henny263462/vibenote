use super::Ask;
use super::widgets::{heading, icon, tip, tool_button};
use crate::board::Board;
use crate::book::book;
use crate::theme::{Colors, colors};
use gpui::{ClickEvent, Context, Div, Entity, EventEmitter, FontWeight, SharedString, Stateful, Subscription, Window, div, prelude::*, px};
use vibenote_core::index::{Mention, Note};

const VIEWS: &[(&str, &str)] = &[("outline", "Gliederung"), ("backlink", "Verweise"), ("tag", "Tags"), ("task", "Aufgaben")];

pub struct Panel {
    board: Option<Entity<Board>>,
    mentions: Option<(u64, String, Vec<Mention>)>,
    all_done: bool,
    _shelf: Subscription,
}

impl EventEmitter<Ask> for Panel {}

impl Panel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let shelf = book(cx);
        Self { board: None, mentions: None, all_done: false, _shelf: cx.observe(&shelf, |_, _, cx| cx.notify()) }
    }

    pub fn follow(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.board = board;
        cx.notify();
    }

    fn note(&self, cx: &Context<Self>) -> Option<std::sync::Arc<Note>> {
        let path = &self.board.as_ref()?.read(cx).page.path;
        book(cx).read(cx).index.notes.get(path).cloned()
    }

    fn row(&self, id: (&'static str, usize), c: &Colors) -> Stateful<Div> {
        let hover = c.hover;
        div().id(id).px(px(9.)).py(px(4.)).rounded(px(7.)).cursor_pointer().text_size(px(13.)).hover(move |style| style.bg(hover))
    }

    fn hint(&self, text: &'static str, c: &Colors) -> Div {
        div().px(px(9.)).pt(px(4.)).text_size(px(12.5)).line_height(px(18.)).text_color(c.low).child(text)
    }

    fn outline(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let Some(note) = self.note(cx).filter(|note| !note.titles.is_empty()) else {
            return div().child(self.hint("Überschriften dieser Seite erscheinen hier.", c));
        };
        let least = note.titles.iter().map(|title| title.level).min().unwrap_or(1);
        let rows: Vec<_> = note
            .titles
            .iter()
            .enumerate()
            .map(|(index, title)| {
                let ask = Ask::Go(note.path.clone(), title.src.clone(), title.offset);
                let deep = (title.level - least) as f32;
                self.row(("title", index), c)
                    .pl(px(9. + deep * 13.))
                    .when(title.level == least, |row| row.font_weight(FontWeight::MEDIUM))
                    .text_color(if title.level == least { c.text } else { c.mid })
                    .child(div().truncate().child(SharedString::from(title.text.clone())))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(ask.clone())))
            })
            .collect();
        div().children(rows)
    }

    fn links(&mut self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let Some(path) = self.board.as_ref().map(|board| board.read(cx).page.path.clone()) else { return div() };
        let (round, index) = (book(cx).read(cx).round, book(cx).read(cx).index.clone());
        if self.mentions.as_ref().is_none_or(|(old, page, _)| *old != round || *page != path) {
            self.mentions = Some((round, path.clone(), index.mentions(&path)));
        }
        let mentions = self.mentions.as_ref().map(|found| found.2.clone()).unwrap_or_default();
        let part = |linked: bool, label: &'static str, empty: &'static str, cx: &mut Context<Self>| {
            let rows: Vec<_> = mentions
                .iter()
                .enumerate()
                .filter(|(_, mention)| mention.linked == linked)
                .map(|(index, mention)| {
                    let path = mention.path.clone();
                    self.row(("mention", index), c)
                        .child(div().truncate().font_weight(FontWeight::MEDIUM).child(SharedString::from(mention.title.clone())))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(c.mid)
                                .line_clamp(3)
                                .child(SharedString::from(mention.line.clone())),
                        )
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| cx.emit(Ask::Open(path.clone(), event.modifiers().control))))
                })
                .collect();
            let none = rows.is_empty();
            div()
                .pb(px(14.))
                .child(div().px(px(9.)).pb(px(3.)).child(heading(label, c)))
                .children(rows)
                .when(none, |part| part.child(self.hint(empty, c)))
        };
        let there = part(true, "Verlinkt von", "Noch keine Seite verlinkt hierher.", cx);
        let named = part(false, "Erwähnt ohne Link", "Keine weiteren Erwähnungen.", cx);
        let links: Vec<_> = self
            .note(cx)
            .map(|note| note.links.clone())
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(place, target)| {
                let found = index.resolve(&target, &path).map(|note| note.path.clone());
                let color = if found.is_some() { c.text } else { c.low };
                self.row(("link", place), c).text_color(color).child(div().truncate().child(SharedString::from(target.clone()))).on_click(
                    cx.listener(move |_, event: &ClickEvent, _, cx| {
                        cx.emit(match &found {
                            Some(path) => Ask::Open(path.clone(), event.modifiers().control),
                            None => Ask::Create(target.clone()),
                        });
                    }),
                )
            })
            .collect();
        div()
            .child(there)
            .child(named)
            .when(!links.is_empty(), |list| list.child(div().px(px(9.)).pb(px(3.)).child(heading("Verlinkt auf", c))).children(links))
    }

    fn tags(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let tags = book(cx).read(cx).index.tags();
        if tags.is_empty() {
            return div().child(self.hint("Schreib #einwort in einen Text, dann steht der Tag hier.", c));
        }
        let hover = c.hover;
        let rows: Vec<_> = tags
            .into_iter()
            .enumerate()
            .map(|(index, (tag, count))| {
                let query = format!("tag:{tag}");
                div()
                    .id(("tag", index))
                    .h(px(26.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(7.))
                    .bg(c.soft)
                    .text_size(px(12.5))
                    .text_color(c.accent)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(format!("#{tag}"))
                    .child(div().text_color(c.low).child(count.to_string()))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Ask::Seek(query.clone()))))
            })
            .collect();
        div().px(px(6.)).flex().flex_wrap().gap(px(5.)).children(rows)
    }

    fn tasks(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let index = book(cx).read(cx).index.clone();
        let todos: Vec<_> = index.todos().into_iter().filter(|(_, todo)| self.all_done || !todo.done).take(300).collect();
        let mut out = div().child(div().px(px(9.)).pb(px(6.)).child(
            super::widgets::link("done", if self.all_done { "Erledigte ausblenden" } else { "Erledigte zeigen" }, c).text_size(px(12.)).on_click(
                cx.listener(|panel, _, _, cx| {
                    panel.all_done = !panel.all_done;
                    cx.notify();
                }),
            ),
        ));
        if todos.is_empty() {
            return out.child(self.hint("Keine offenen Aufgaben im Notizbuch.", c));
        }
        let mut last = String::new();
        for (index, (note, todo)) in todos.into_iter().enumerate() {
            if last != note.path {
                last = note.path.clone();
                out = out.child(div().px(px(9.)).pt(px(8.)).pb(px(2.)).child(heading(note.title.clone(), c)));
            }
            let (ask, tick) =
                (Ask::Go(note.path.clone(), todo.src.clone(), todo.offset), Ask::Tick(note.path.clone(), todo.src.clone(), todo.offset));
            let mark = div()
                .id(("tick", index))
                .size(px(15.))
                .mt(px(3.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(if todo.done { c.main } else { c.track })
                .when(todo.done, |mark| mark.bg(c.main).child(icon("check", 11., gpui::white())))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(tick.clone());
                }));
            let text = div().min_w_0().line_clamp(3).text_color(if todo.done { c.low } else { c.text }).child(SharedString::from(todo.text.clone()));
            out = out.child(
                self.row(("todo", index), c)
                    .flex()
                    .gap(px(8.))
                    .child(mark)
                    .child(text)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(ask.clone()))),
            );
        }
        out
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let view = book(cx).read(cx).saved.panel_view.min(VIEWS.len() - 1);
        let tabs: Vec<_> = VIEWS
            .iter()
            .enumerate()
            .map(|(index, (name, label))| {
                tool_button(*name, name, index == view, &c)
                    .tooltip(tip(*label, ""))
                    .on_click(cx.listener(move |_, _, _, cx| book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.panel_view = index))))
            })
            .collect();
        let body = match view {
            0 => self.outline(&c, cx),
            1 => self.links(&c, cx),
            2 => self.tags(&c, cx),
            _ => self.tasks(&c, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .border_1()
            .border_color(c.line)
            .bg(c.panel)
            .overflow_hidden()
            .child(div().h(px(42.)).px(px(8.)).flex().flex_none().items_center().gap(px(2.)).border_b_1().border_color(c.line).children(tabs))
            .child(
                div()
                    .id(("panel", view))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(5.))
                    .py(px(10.))
                    .child(div().px(px(9.)).pb(px(8.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(VIEWS[view].1))
                    .child(body),
            )
    }
}
