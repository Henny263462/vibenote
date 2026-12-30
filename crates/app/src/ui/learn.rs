use super::Ask;
use super::passage::Passage;
use super::widgets::{card, icon, main_button, small_icon, tip};
use crate::book::book;
use crate::cloud::cloud;
use crate::theme::{Colors, colors};
use gpui::{Context, Div, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, Stateful, Window, div, prelude::*, px};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use vibenote_core::cards::{Card, Memory, Standing, Trace};
use vibenote_core::vault::{Vault, split};
use vibenote_lang::{many, t};

const SAMPLE: &str = "der Hund :: the dog\n\nle chien ::: the dog\n\n$f(x) = x^2$\n?\n$f'(x) = 2x$";

pub(super) struct Deck {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub page: bool,
    pub fresh: usize,
    pub due: usize,
    pub all: usize,
}

pub(super) struct Round {
    pub title: String,
    pub waiting: Vec<(String, Card)>,
    pub again: Vec<(String, Card)>,
    pub now: Option<(String, Card)>,
    pub turned: bool,
    pub done: usize,
    pub right: usize,
    pub before: Vec<(String, Card, Option<Trace>, bool)>,
}

pub struct Learn {
    pub(super) focus: FocusHandle,
    pub(super) vault: Option<Arc<Vault>>,
    pub(super) memory: Memory,
    cards: Vec<(String, Card)>,
    decks: Vec<Deck>,
    pub(super) round: Option<Round>,
    pub(super) passage: Passage,
}

impl EventEmitter<Ask> for Learn {}

impl Learn {
    pub fn new(only: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shelf = book(cx).read(cx);
        let (vault, index) = (shelf.vault.clone(), shelf.index.clone());
        let mut seen = HashSet::new();
        let cards = index.notes.values().flat_map(|note| note.cards.iter().map(|card| (note.path.clone(), card.clone())));
        let cards: Vec<_> = cards.filter(|(_, card)| seen.insert(card.id.clone())).collect();
        let mut memory = vault.as_ref().map(|vault| Memory::load(vault)).unwrap_or_default();
        if let Some(vault) = &vault {
            cloud(cx).read(cx).recall(&vault.root, &mut memory, cx);
        }
        memory.adopt(cards.iter().map(|(_, card)| card));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut learn = Self { focus, vault, memory, cards, decks: Vec::new(), round: None, passage: Passage::default() };
        learn.count(cx);
        if let Some(path) = only {
            learn.begin(path, cx);
        }
        learn
    }

    pub(super) fn count(&mut self, cx: &Context<Self>) {
        let now = vibenote_core::now();
        let mut found: BTreeMap<Vec<String>, Deck> = BTreeMap::new();
        for (path, card) in &self.cards {
            let standing = self.memory.standing(&card.id, &now);
            let mut at = path.clone();
            loop {
                let page = at == *path;
                let deck = found.entry(at.split('/').map(String::from).collect()).or_insert_with(|| {
                    let name = if page { book(cx).read(cx).index.notes[path].title.clone() } else { split(&at).1.to_string() };
                    Deck { depth: at.matches('/').count(), path: at.clone(), name, page, fresh: 0, due: 0, all: 0 }
                });
                deck.all += 1;
                deck.fresh += usize::from(standing == Standing::New);
                deck.due += usize::from(standing == Standing::Due);
                match split(&at).0 {
                    "" => break,
                    folder => at = folder.to_string(),
                }
            }
        }
        self.decks = found.into_values().collect();
    }

    pub(super) fn begin(&mut self, path: &str, cx: &mut Context<Self>) {
        let now = vibenote_core::now();
        let inside = |other: &str| path.is_empty() || other == path || other.strip_prefix(path).is_some_and(|rest| rest.starts_with('/'));
        let mine = || self.cards.iter().filter(|(path, _)| inside(path));
        let mut due: Vec<_> = mine().filter(|(_, card)| self.memory.standing(&card.id, &now) == Standing::Due).cloned().collect();
        due.sort_by_key(|(_, card)| self.memory.cards.get(&card.id).map(|trace| trace.due));
        let left = self.memory.left(book(cx).read(cx).saved.fresh, &now);
        let fresh = mine().filter(|(_, card)| self.memory.standing(&card.id, &now) == Standing::New).take(left);
        due.extend(fresh.cloned());
        due.reverse();
        let title = self.decks.iter().find(|deck| deck.path == path).map_or(t("All cards").to_string(), |deck| deck.name.clone());
        let mut round = Round { title, waiting: due, again: Vec::new(), now: None, turned: false, done: 0, right: 0, before: Vec::new() };
        round.now = round.waiting.pop();
        self.round = Some(round);
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        match key {
            "space" | "enter" if self.round.is_none() => self.begin("", cx),
            "z" if event.keystroke.modifiers.control => self.undo(cx),
            "backspace" => self.undo(cx),
            "space" | "enter" => self.turn(cx),
            "1" | "2" | "3" | "4" => self.rate(key.parse::<usize>().unwrap_or(1) - 1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn row(&self, index: usize, deck: &Deck, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (hover, path) = (c.hover, deck.path.clone());
        let number = |count: usize, color: gpui::Hsla| {
            let color = if count > 0 { color } else { c.low.into() };
            div().w(px(62.)).flex_none().text_right().text_color(color).child(count.to_string())
        };
        div()
            .id(("deck", index))
            .h(px(34.))
            .pl(px(10. + 18. * deck.depth as f32))
            .pr(px(12.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(9.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(icon(if deck.page { "page" } else { "folder" }, 15., c.low))
            .child(div().flex_1().min_w_0().truncate().child(deck.name.clone()))
            .child(number(deck.fresh, c.accent.into()))
            .child(number(deck.due, c.text.into()))
            .child(number(deck.all, c.low.into()))
            .on_click(cx.listener(move |learn, _, _, cx| learn.begin(&path, cx)))
    }

    fn most(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let most = book(cx).read(cx).saved.fresh;
        let step = |id: &'static str, name: &str, by: i32, cx: &mut Context<Self>| {
            small_icon(id, name, c).on_click(cx.listener(move |_, _, _, cx| {
                book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.fresh = (saved.fresh as i32 + by).clamp(0, 500) as usize));
                cx.notify();
            }))
        };
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .text_size(px(12.5))
            .text_color(c.mid)
            .child(div().pr(px(6.)).child(t("New cards each day")))
            .child(step("less", "minus", -5, cx))
            .child(div().w(px(28.)).text_center().text_color(c.text).child(most.to_string()))
            .child(step("more", "plus", 5, cx))
    }

    fn shelf(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let small = |text: &'static str| div().w(px(62.)).flex_none().text_right().child(text);
        let head = div()
            .px(px(22.))
            .pt(px(20.))
            .pb(px(12.))
            .flex()
            .items_center()
            .child(div().flex_1().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(t("Flashcards")))
            .child(small_icon("shut", "x", c).tooltip(tip(t("Close"), "Esc")).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close))));
        if self.cards.is_empty() {
            let help = div().px(px(22.)).flex().flex_col().gap(px(12.)).text_color(c.mid).line_height(px(21.));
            return div().child(head).child(
                help.child(t("Write cards anywhere in your notes. VibeNote finds them and asks you again just before you forget them."))
                    .child(
                        div().p(px(14.)).rounded(px(9.)).bg(c.bg).text_color(c.text).font_family(crate::theme::MONO).text_size(px(13.)).child(SAMPLE),
                    )
                    .child(t(
                        "Two colons ask from left to right, three ask in both directions. A line with only a question mark splits longer cards.",
                    ))
                    .child(t("On pages with the tag #cards, every highlighted word becomes a gap to fill.")),
            );
        }
        let now = vibenote_core::now();
        let top = || self.decks.iter().filter(|deck| deck.depth == 0);
        let (fresh, due) = (top().map(|deck| deck.fresh).sum::<usize>(), top().map(|deck| deck.due).sum::<usize>());
        let today = due + fresh.min(self.memory.left(book(cx).read(cx).saved.fresh, &now));
        let titles = div()
            .px(px(24.))
            .pb(px(4.))
            .flex()
            .text_size(px(11.5))
            .text_color(c.low)
            .child(div().flex_1())
            .child(small(t("New")))
            .child(small(t("Due")))
            .child(small(t("Total")));
        let rows: Vec<_> = self.decks.iter().enumerate().map(|(index, deck)| self.row(index, deck, c, cx)).collect();
        let learn =
            main_button("learn", many(today, "Learn 1 card", "Learn {} cards"), c).on_click(cx.listener(|learn, _, _, cx| learn.begin("", cx)));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(head)
            .child(titles)
            .child(div().id("decks").flex_1().min_h_0().px(px(12.)).overflow_y_scroll().flex().flex_col().text_size(px(13.5)).children(rows))
            .child(div().p(px(16.)).flex().items_center().justify_between().border_t_1().border_color(c.line).child(self.most(c, cx)).child(
                if today > 0 { learn.into_any_element() } else { div().text_color(c.mid).child(t("Nothing to learn right now")).into_any_element() },
            ))
    }
}

impl Render for Learn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let body = if self.round.is_some() { self.study(&c, window, cx) } else { self.shelf(&c, cx) };
        card(&c)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .w(px(super::study::WIDE))
            .h(px(super::study::HIGH))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(body.flex_1())
    }
}
