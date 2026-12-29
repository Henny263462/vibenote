use super::Ask;
use super::widgets::{card, icon};
use crate::book::book;
use crate::theme::colors;
use gpui::{
    Context, Entity, EventEmitter, FontWeight, HighlightStyle, KeyDownEvent, ScrollHandle, SharedString, StyledText, Subscription, Task, Window, div,
    prelude::*, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use std::path::PathBuf;
use vibenote_core::search::fuzzy;
use vibenote_lang::t;

const PAGES: usize = 12;

#[derive(Clone)]
pub(super) enum Pick {
    Page(String),
    Go(Ask),
    Run(&'static str),
    Template(String),
    Book(PathBuf),
    Create(String),
    Shut,
}

pub(super) struct Row {
    pub icon: &'static str,
    pub title: String,
    pub note: String,
    pub pick: Pick,
    pub glow: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Pages,
    Commands,
    Templates,
    Books,
}

pub struct Palette {
    pub(super) mode: Mode,
    input: Entity<InputState>,
    pub(super) rows: Vec<Row>,
    pub(super) skip: usize,
    at: usize,
    scroll: ScrollHandle,
    pub(super) texts: Option<Task<()>>,
    _watch: Subscription,
}

impl EventEmitter<Ask> for Palette {}

impl Palette {
    fn new(mode: Mode, hint: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        input.update(cx, |input, cx| input.focus(window, cx));
        let watch = cx.subscribe_in(&input, window, |palette, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => palette.fill(cx),
            InputEvent::PressEnter { .. } => palette.take(palette.at, window.modifiers().control, cx),
            _ => {}
        });
        let mut palette = Self { mode, input, rows: Vec::new(), skip: 0, at: 0, scroll: ScrollHandle::new(), texts: None, _watch: watch };
        palette.fill(cx);
        palette
    }

    pub fn pages(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(Mode::Pages, t("Find or create a page"), window, cx)
    }

    pub fn beside(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::new(Mode::Pages, t("Which page do you want beside this one?"), window, cx);
        palette.skip = 1;
        palette.fill(cx);
        palette
    }

    pub fn commands(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(Mode::Commands, t("Find a command"), window, cx)
    }

    pub fn templates(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(Mode::Templates, t("Choose a template"), window, cx)
    }

    pub fn books(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(Mode::Books, t("Choose a notebook"), window, cx)
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value().trim().to_string();
        let mut found: Vec<(i64, usize, Row)> = Vec::new();
        for (index, (mut row, names)) in self.all(cx).into_iter().enumerate() {
            let direct = fuzzy(&query, &row.title);
            let score = match &direct {
                Some((score, glow)) => {
                    row.glow = glow.clone();
                    *score
                }
                None => match names.iter().filter_map(|name| fuzzy(&query, name)).map(|found| found.0).max() {
                    Some(score) => score - 5,
                    None => match fuzzy(&query, &format!("{} {}", row.note, row.title)) {
                        Some((score, _)) if self.mode == Mode::Pages => score - 40,
                        _ => continue,
                    },
                },
            };
            found.push((score, index, row));
        }
        if !query.is_empty() {
            found.sort_by_key(|(score, index, _)| (std::cmp::Reverse(*score), *index));
        }
        let known = found.iter().any(|(_, _, row)| row.title.to_lowercase() == query.to_lowercase());
        self.rows = found.into_iter().take(if self.mode == Mode::Pages && !query.is_empty() { PAGES } else { 60 }).map(|(_, _, row)| row).collect();
        self.texts = None;
        if self.mode == Mode::Pages && query.chars().count() > 1 {
            self.look(query.clone(), cx);
        }
        if self.mode == Mode::Pages && !query.is_empty() && !known {
            self.rows.push(Row {
                icon: "plus",
                title: query.clone(),
                note: t("create new page").into(),
                pick: Pick::Create(query),
                glow: Vec::new(),
            });
        }
        self.at = 0;
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    fn take(&mut self, index: usize, fresh: bool, cx: &mut Context<Self>) {
        let Some(pick) = self.rows.get(index).map(|row| row.pick.clone()) else { return };
        match pick {
            Pick::Page(path) => cx.emit(Ask::Open(path, fresh)),
            Pick::Go(ask) => cx.emit(ask.fresh(fresh)),
            Pick::Run(id) => cx.emit(Ask::Run(id)),
            Pick::Create(name) => cx.emit(Ask::Create(name)),
            Pick::Template(path) => cx.emit(Ask::Template(path)),
            Pick::Book(path) => {
                cx.emit(Ask::Close);
                book(cx).update(cx, |book, cx| book.open(&path, cx));
            }
            Pick::Shut => {
                cx.emit(Ask::Close);
                book(cx).update(cx, |book, cx| book.shut(cx));
            }
        }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.rows.len().max(1);
        self.at = match event.keystroke.key.as_str() {
            "down" => (self.at + 1) % count,
            "up" => (self.at + count - 1) % count,
            "pagedown" => (self.at + 8).min(count - 1),
            "pageup" => self.at.saturating_sub(8),
            _ => return,
        };
        self.scroll.scroll_to_item(self.at);
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let glow = HighlightStyle { color: Some(c.accent.into()), font_weight: Some(FontWeight::SEMIBOLD), ..HighlightStyle::default() };
        let rows: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let on = index == self.at;
                let marks: Vec<_> = row.glow.iter().filter_map(|at| Some((*at..at + row.title[*at..].chars().next()?.len_utf8(), glow))).collect();
                div()
                    .id(("pick", index))
                    .h(px(36.))
                    .px(px(11.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(11.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(on, |row| row.bg(c.hover))
                    .child(icon(row.icon, 16., if on { c.accent } else { c.low }))
                    .child(div().flex_1().min_w_0().truncate().child(StyledText::new(SharedString::from(row.title.clone())).with_highlights(marks)))
                    .child(div().max_w(px(230.)).truncate().text_size(px(12.)).text_color(c.low).child(row.note.clone()))
                    .on_mouse_move(cx.listener(move |palette, _, _, cx| {
                        if palette.at != index {
                            palette.at = index;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |palette, event: &gpui::ClickEvent, _, cx| palette.take(index, event.modifiers().control, cx)))
            })
            .collect();
        let empty = match self.mode {
            Mode::Templates => t("Create pages in the section “Templates” and they show up here."),
            _ => t("Nothing found"),
        };
        card(&c)
            .w(px(600.))
            .h(px(460.))
            .mb(px(90.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .capture_key_down(cx.listener(Self::key))
            .child(
                div()
                    .h(px(50.))
                    .px(px(15.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .border_b_1()
                    .border_color(c.line)
                    .child(icon("search", 16., c.low))
                    .child(Input::new(&self.input).appearance(false).bordered(false).focus_bordered(false)),
            )
            .child(
                div()
                    .id("picks")
                    .flex_1()
                    .min_h_0()
                    .p(px(6.))
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .text_size(px(13.5))
                    .when(rows.is_empty(), |list| list.child(div().p(px(12.)).text_color(c.low).child(empty)))
                    .children(rows),
            )
    }
}
