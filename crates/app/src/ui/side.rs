use super::Ask;
use super::found::Seek;
use super::tree::Lands;
use super::widgets::{heading, icon, small_icon, tip};
use crate::board::Board;
use crate::book::{Told, book};
use crate::theme::{Colors, colors};
use gpui::{Context, Div, Entity, EventEmitter, FontWeight, SharedString, Subscription, UniformListScrollHandle, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use vibenote_lang::t;

pub struct Side {
    pub(super) search: Entity<InputState>,
    pub(super) seek: Seek,
    pub(super) here: Option<String>,
    pub(super) rename: Option<(String, Entity<InputState>, Subscription)>,
    pub(super) lands: Option<Lands>,
    pub(super) scroll: UniformListScrollHandle,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Ask> for Side {}

impl Side {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("Search")));
        let shelf = book(cx);
        let watch = vec![
            cx.observe(&shelf, |_, _, cx| cx.notify()),
            cx.observe(&crate::cloud::cloud(cx), |_, _, cx| cx.notify()),
            cx.subscribe_in(&shelf, window, |side, _, told: &Told, window, cx| {
                if matches!(told, Told::Opened) {
                    side.seek("", window, cx);
                }
            }),
            cx.subscribe(&search, |side, _, event: &InputEvent, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    if let Some(ask) = side.first() {
                        cx.emit(ask);
                    }
                }
                _ => {}
            }),
        ];
        Self { search, seek: Seek::default(), here: None, rename: None, lands: None, scroll: UniformListScrollHandle::new(), _watch: watch }
    }

    pub fn moved(&mut self, moved: &[(String, String)], board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.here = board.map(|board| vibenote_core::index::follow(&board.read(cx).page.path, moved));
        cx.notify();
    }

    pub fn follow(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        let here = board.map(|board| board.read(cx).page.path.clone());
        if self.here != here {
            self.here = here;
            self.reveal(cx);
        }
        cx.notify();
    }

    pub fn seek(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| {
            search.set_value(query.to_string(), window, cx);
            if !query.is_empty() {
                search.focus(window, cx);
            }
        });
        cx.notify();
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.focus(window, cx));
    }

    fn stars(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let shelf = book(cx).read(cx);
        let starred: Vec<String> = shelf.saved.desk_now().starred.into_iter().filter(|path| shelf.tree.find(path).is_some()).collect();
        if starred.is_empty() {
            return None;
        }
        let hover = c.hover;
        let rows: Vec<_> = starred
            .into_iter()
            .take(8)
            .enumerate()
            .map(|(index, path)| {
                let name = SharedString::from(vibenote_core::vault::title(&path).to_string());
                let menu = path.clone();
                div()
                    .id(("star", index))
                    .h(px(28.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .hover(move |style| style.bg(hover))
                    .child(icon("starred", 14., c.accent))
                    .child(div().min_w_0().truncate().child(name))
                    .on_click(cx.listener(move |_, event: &gpui::ClickEvent, _, cx| cx.emit(Ask::Open(path.clone(), event.modifiers().control))))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |_, event: &gpui::MouseDownEvent, _, cx| cx.emit(Ask::Menu(event.position, menu.clone()))),
                    )
            })
            .collect();
        Some(div().flex_none().pb(px(10.)).child(div().px(px(9.)).pb(px(3.)).child(heading(t("Bookmarks"), c))).children(rows))
    }
}

impl Render for Side {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().trim().to_string();
        self.look(query, cx);
        let c = colors(cx);
        let name = book(cx).read(cx).vault.as_ref().map(|vault| vault.name()).unwrap_or_default();
        let filled = !self.search.read(cx).value().is_empty();
        let field = div()
            .h(px(32.))
            .mb(px(8.))
            .pl(px(9.))
            .pr(px(3.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(c.line)
            .bg(c.panel)
            .text_size(px(13.))
            .child(icon("search", 14., c.low))
            .child(Input::new(&self.search).appearance(false).bordered(false).focus_bordered(false))
            .child(small_icon("filters", "filter", &c).size(px(24.)).tooltip(tip(t("Search filters"), "")).on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|_, event: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(Ask::Filters(event.position));
                }),
            ))
            .when(filled, |field| {
                field.child(small_icon("search-x", "x", &c).size(px(24.)).on_click(cx.listener(|side, _, window, cx| side.seek("", window, cx))))
            });
        let list = match &self.seek.found {
            Some(found) => self.found(found, &c, cx).into_any_element(),
            None => {
                let head = div()
                    .pl(px(9.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(div().flex_1().child(heading(t("Pages"), &c)))
                    .child(
                        small_icon("new-folder", "folderplus", &c)
                            .size(px(26.))
                            .tooltip(tip(t("New section"), ""))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("page.folder")))),
                    )
                    .child(
                        small_icon("new-page", "plus", &c)
                            .size(px(26.))
                            .tooltip(tip(t("New page"), t("Ctrl N")))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("page.new")))),
                    );
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .children(self.stars(&c, cx))
                    .child(head)
                    .child(self.tree(&c, window, cx))
                    .into_any_element()
            }
        };
        let hover = c.hover;
        let foot = div()
            .flex_none()
            .pt(px(6.))
            .flex()
            .items_center()
            .child(
                div()
                    .id("book")
                    .h(px(32.))
                    .px(px(9.))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .hover(move |style| style.bg(hover))
                    .tooltip(tip(t("Switch notebook"), ""))
                    .child(icon("book", 15., c.accent))
                    .child(div().min_w_0().truncate().child(name))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("app.book")))),
            )
            .children(self.sync_sign(&c, cx))
            .child(small_icon("trash", "trash", &c).tooltip(tip(t("Trash"), "")).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("app.trash")))));
        div().size_full().flex().flex_col().pl(px(8.)).pb(px(2.)).child(field).child(list).child(foot)
    }
}
