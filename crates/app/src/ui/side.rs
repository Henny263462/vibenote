use super::Ask;
use super::tree::Lands;
use super::widgets::{heading, icon, small_icon, tip};
use crate::board::Board;
use crate::book::{Told, book};
use crate::theme::{Colors, colors};
use gpui::{
    Context, Div, Entity, EventEmitter, FontWeight, HighlightStyle, SharedString, Stateful, StyledText, Subscription, UniformListScrollHandle,
    Window, div, prelude::*, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use vibenote_core::index::Hit;

pub struct Side {
    search: Entity<InputState>,
    hits: Option<(u64, String, Vec<Hit>)>,
    pub(super) here: Option<String>,
    pub(super) rename: Option<(String, Entity<InputState>, Subscription)>,
    pub(super) lands: Option<Lands>,
    pub(super) scroll: UniformListScrollHandle,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Ask> for Side {}

impl Side {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Suchen"));
        let shelf = book(cx);
        let watch = vec![
            cx.observe(&shelf, |_, _, cx| cx.notify()),
            cx.subscribe_in(&shelf, window, |side, _, told: &Told, window, cx| {
                if matches!(told, Told::Opened) {
                    side.seek("", window, cx);
                }
            }),
            cx.subscribe(&search, |side, _, event: &InputEvent, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    if let Some(hit) = side.hits.as_ref().and_then(|hits| hits.2.first()) {
                        cx.emit(Ask::Open(hit.path.clone(), false));
                    }
                }
                _ => {}
            }),
        ];
        Self { search, hits: None, here: None, rename: None, lands: None, scroll: UniformListScrollHandle::new(), _watch: watch }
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

    fn look(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_string();
        if query.is_empty() {
            self.hits = None;
            return;
        }
        let (round, index) = (book(cx).read(cx).round, book(cx).read(cx).index.clone());
        if self.hits.as_ref().is_none_or(|(old, text, _)| *old != round || *text != query) {
            let hits = index.search(&query, 80);
            self.hits = Some((round, query, hits));
        }
    }

    fn hits(&self, hits: &[Hit], c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let hover = c.hover;
        let count = match hits.len() {
            0 => "Nichts gefunden".to_string(),
            1 => "1 Seite".into(),
            80 => "Die ersten 80 Seiten".into(),
            count => format!("{count} Seiten"),
        };
        let rows: Vec<_> = hits
            .iter()
            .enumerate()
            .map(|(index, hit)| {
                let path = hit.path.clone();
                let glow = HighlightStyle { color: Some(c.accent.into()), font_weight: Some(FontWeight::SEMIBOLD), ..HighlightStyle::default() };
                let line = StyledText::new(SharedString::from(hit.line.clone()))
                    .with_highlights(hit.marks.iter().map(|mark| (mark.clone(), glow)).collect::<Vec<_>>());
                div()
                    .id(("hit", index))
                    .px(px(9.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).truncate().child(SharedString::from(hit.title.clone())))
                    .when(!hit.line.is_empty(), |row| {
                        row.child(div().text_size(px(12.)).line_height(px(17.)).text_color(c.mid).line_clamp(3).child(line))
                    })
                    .on_click(cx.listener(move |_, event: &gpui::ClickEvent, _, cx| cx.emit(Ask::Open(path.clone(), event.modifiers().control))))
            })
            .collect();
        div().id("hits").flex_1().min_h_0().overflow_y_scroll().child(div().px(px(9.)).pb(px(6.)).child(heading(count, c))).children(rows).when(
            hits.is_empty(),
            |list| {
                list.child(
                    div()
                        .px(px(9.))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(c.low)
                        .child("Filter: tag:mathe, pfad:schule, titel:plan, aufgabe:offen, \"genauer Satz\", -ohne"),
                )
            },
        )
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
        Some(div().flex_none().pb(px(10.)).child(div().px(px(9.)).pb(px(3.)).child(heading("Lesezeichen", c))).children(rows))
    }

    fn quick(&self, id: &'static str, name: &'static str, label: &'static str, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let hover = c.hover;
        div()
            .id(id)
            .h(px(28.))
            .px(px(9.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(c.mid)
            .hover(move |style| style.bg(hover))
            .child(icon(name, 15., c.low))
            .child(label)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Ask::Run(id))))
    }
}

impl Render for Side {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.look(cx);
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
            .when(filled, |field| {
                field.child(small_icon("search-x", "x", &c).size(px(24.)).on_click(cx.listener(|side, _, window, cx| side.seek("", window, cx))))
            });
        let list = match &self.hits {
            Some((_, _, hits)) => self.hits(hits, &c, cx).into_any_element(),
            None => {
                let head = div()
                    .pl(px(9.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(div().flex_1().child(heading("Seiten", &c)))
                    .child(
                        small_icon("new-folder", "folderplus", &c)
                            .size(px(26.))
                            .tooltip(tip("Neuer Abschnitt", ""))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("page.folder")))),
                    )
                    .child(
                        small_icon("new-page", "plus", &c)
                            .size(px(26.))
                            .tooltip(tip("Neue Seite", "Strg N"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("page.new")))),
                    );
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.quick("page.today", "calendar", "Tagesnotiz", &c, cx))
                    .child(div().h(px(10.)).flex_none())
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
                    .tooltip(tip("Notizbuch wechseln", ""))
                    .child(icon("book", 15., c.accent))
                    .child(div().min_w_0().truncate().child(name))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("app.book")))),
            )
            .child(
                small_icon("trash", "trash", &c).tooltip(tip("Papierkorb", "")).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("app.trash")))),
            );
        div().size_full().flex().flex_col().pl(px(8.)).pb(px(2.)).child(field).child(list).child(foot)
    }
}
