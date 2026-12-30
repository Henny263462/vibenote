use super::Ask;
use super::graph::Net;
use super::menu::Menu;
use super::side::Side;
use super::tasks::Tasks;
use super::welcome::Welcome;
use crate::board::{Board, Said, View};
use crate::book::book;
use crate::theme::{self, FONT, colors};
use gpui::{AnyView, Context, Entity, EntityId, FocusHandle, SharedString, Subscription, Task, Window, div, prelude::*, px};
use std::collections::HashMap;
use vibenote_core::page::Page;
use vibenote_lang::tf;

pub enum Tab {
    Page(Entity<Board>, #[allow(dead_code)] Subscription),
    Net(Entity<Net>, #[allow(dead_code)] Subscription),
    Tasks(Entity<Tasks>, #[allow(dead_code)] Subscription),
}

pub struct Main {
    pub(super) focus: FocusHandle,
    pub(super) side: Entity<Side>,
    welcome: Entity<Welcome>,
    pub(super) tabs: Vec<Tab>,
    pub(super) active: Option<usize>,
    pub(super) menu: Option<Menu>,
    pub over: Option<(AnyView, Subscription)>,
    pub(super) desk: Option<super::settings::Desk>,
    pub(super) toast: Option<(SharedString, bool, Task<()>)>,
    pub(super) gap: Option<usize>,
    pub(super) half: Option<bool>,
    pub(super) now: Option<EntityId>,
    pub(super) pair: Option<[EntityId; 2]>,
    pub(super) aside: bool,
    pub(super) shut: Vec<String>,
    pub(super) trail: Vec<String>,
    pub(super) step: usize,
    pub(super) grown: bool,
    pub(super) views: HashMap<String, View>,
    _watch: Vec<Subscription>,
}

impl Main {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (side, welcome) = (cx.new(|cx| Side::new(window, cx)), cx.new(|cx| Welcome::new(window, cx)));
        let shelf = book(cx);
        let mut watch = vec![
            cx.subscribe_in(&shelf, window, Self::hear),
            cx.observe_in(&shelf, window, |main, _, window, cx| main.begin(window, cx)),
            cx.subscribe(&crate::renew::renew(cx), |_, _, _, cx| cx.notify()),
            cx.subscribe_in(&side, window, |main, _, ask: &Ask, window, cx| main.ask(ask, window, cx)),
            cx.subscribe_in(&welcome, window, |main, _, ask: &Ask, window, cx| main.ask(ask, window, cx)),
            cx.observe_window_appearance(window, |_, window, cx| {
                theme::apply(window, cx);
            }),
            cx.observe_window_activation(window, |main, window, cx| {
                if !window.is_window_active() {
                    main.save_all(window, cx);
                }
            }),
        ];
        watch.extend(Self::watch_deck(cx));
        let mut main = Self {
            focus: cx.focus_handle(),
            side,
            welcome,
            tabs: Vec::new(),
            active: None,
            menu: None,
            over: None,
            desk: None,
            toast: None,
            gap: None,
            half: None,
            now: None,
            pair: None,
            aside: false,
            shut: Vec::new(),
            trail: Vec::new(),
            step: 0,
            grown: false,
            views: HashMap::new(),
            _watch: watch,
        };
        main.restore(window, cx);
        main.answer(window, cx);
        main
    }

    pub(super) fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (0..self.tabs.len()).for_each(|index| self.leave(index, cx));
        (self.tabs, self.active, self.trail, self.step) = (Vec::new(), None, Vec::new(), 0);
        self.shut.clear();
        self.views.clear();
        (self.pair, self.now) = (None, None);
        let desk = book(cx).read(cx).saved.desk_now();
        for path in &desk.tabs {
            self.open(path, true, window, cx);
        }
        if self.tabs.is_empty() {
            let first = book(cx).read(cx).tree.pages().first().map(|page| page.path.clone());
            if let Some(first) = first {
                self.open(&first, true, window, cx);
            }
        } else {
            self.show(desk.active.map(|active| active.min(self.tabs.len() - 1)), window, cx);
            self.pair = desk.pair.and_then(|[left, right]| Some([self.tabs.get(left)?.id(), self.tabs.get(right)?.id()]));
            self.remember(cx);
        }
        let focus = self.focus.clone();
        if self.tabs.is_empty() {
            window.focus(&focus, cx);
        }
    }

    pub fn board(&self) -> Option<Entity<Board>> {
        match self.tabs.get(self.active?)? {
            Tab::Page(board, _) => Some(board.clone()),
            _ => None,
        }
    }

    pub fn open(&mut self, path: &str, fresh: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Board>> {
        if std::mem::take(&mut self.aside) {
            return self.beside(path, window, cx);
        }
        let open = self.tabs.iter().position(|tab| matches!(tab, Tab::Page(board, _) if board.read(cx).page.path == path));
        if let Some(index) = open {
            self.show(Some(index), window, cx);
            return self.board();
        }
        let vault = book(cx).read(cx).vault.clone()?;
        let page = match Page::load(&vault, path) {
            Ok(page) => page,
            Err(error) => {
                self.say(tf("“{}” cannot be opened: {}", &[&path, &format!("{error:#}")]), true, cx);
                return None;
            }
        };
        if !fresh {
            self.aim_page();
        }
        let view = self.views.get(path).copied();
        let board = cx.new(|cx| Board::new(vault, page, window, cx));
        if let Some(view) = view {
            board.update(cx, |board, _| board.view = view);
        }
        let watch = cx.subscribe_in(&board, window, Self::said);
        let tab = Tab::Page(board.clone(), watch);
        let index = match self.active.filter(|index| !fresh && matches!(self.tabs.get(*index), Some(Tab::Page(..)))) {
            Some(index) => {
                self.leave(index, cx);
                self.tabs[index] = tab;
                index
            }
            None => {
                let index = self.active.map_or(self.tabs.len(), |index| index + 1).min(self.tabs.len());
                self.tabs.insert(index, tab);
                index
            }
        };
        self.show(Some(index), window, cx);
        Some(board)
    }

    pub(super) fn leave(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(Tab::Page(board, _)) = self.tabs.get(index) {
            let board = board.clone();
            board.update(cx, |board, cx| {
                board.finish(cx);
                board.save(cx);
            });
            let board = board.read(cx);
            self.views.insert(board.page.path.clone(), board.view);
        }
    }

    pub fn show(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.active = index.filter(|index| *index < self.tabs.len());
        let old = self.now;
        self.settle();
        if let Some(Tab::Page(board, _)) =
            old.filter(|old| self.pair.is_some() && self.now != Some(*old)).and_then(|old| self.tabs.get(self.place_of(old)?))
        {
            board.update(cx, |board, cx| board.finish(cx));
        }
        self.menu = None;
        let focus = match self.active.map(|index| &self.tabs[index]) {
            Some(Tab::Page(board, _)) => {
                let (focus, path) = (board.read(cx).focus.clone(), board.read(cx).page.path.clone());
                if self.trail.get(self.step) != Some(&path) {
                    self.trail.truncate(self.step + 1);
                    self.trail.push(path.clone());
                    self.step = self.trail.len() - 1;
                }
                book(cx).update(cx, |book, _| book.saved.desk().visited(&path));
                focus
            }
            _ => self.focus.clone(),
        };
        let board = self.board();
        let here = board.as_ref().map(|board| board.read(cx).page.path.clone());
        if here.is_none() || self.side.read(cx).renames() != here.as_deref() {
            window.focus(&focus, cx);
        }
        self.side.update(cx, |side, cx| side.follow(board, cx));
        self.remember(cx);
        cx.notify();
    }

    pub(super) fn drop_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.remove(index);
        let next = match self.active {
            Some(active) if active > index => Some(active - 1),
            Some(active) if active == index => (!self.tabs.is_empty()).then(|| index.min(self.tabs.len() - 1)),
            other => other,
        };
        self.show(next, window, cx);
    }

    pub fn close(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(index, cx);
        if let Some(Tab::Page(board, _)) = self.tabs.get(index) {
            self.shut.push(board.read(cx).page.path.clone());
        }
        self.drop_tab(index, window, cx);
    }

    fn said(&mut self, board: &Entity<Board>, said: &Said, window: &mut Window, cx: &mut Context<Self>) {
        match said {
            Said::Here => {
                let index = self.place_of(board.entity_id()).filter(|index| self.active != Some(*index));
                if index.is_some() {
                    self.show(index, window, cx);
                }
            }
            Said::Follow(target, fresh) => self.follow(target.clone(), *fresh, window, cx),
            Said::When(src, at, plan) => {
                let path = board.read(cx).page.path.clone();
                self.when(super::Chore { path, src: src.clone(), at: *at, text: None }, *plan, window, cx);
            }
            Said::Run(id) => self.run(id, window, cx),
            Said::Rename(name) => {
                let path = board.read(cx).page.path.clone();
                self.rename(&path, name, cx);
            }
            Said::Menu(at) => self.menu = Some(self.board_menu(*at, board, cx)),
            Said::Choose(paths, spot) => self.menu = Some(self.file_menu(window.mouse_position(), board, paths, *spot)),
            Said::Strip(at, strip) => self.menu = Some(self.strip_menu(*at, strip, cx)),
            Said::Style(at, id) => self.menu = Some(self.style_menu(*at, board, id, cx)),
            Said::Rest(at, ids) => self.menu = Some(self.rest_menu(*at, board, ids, cx)),
            Said::More(at) => self.menu = Some(self.more_menu(*at, cx)),
            Said::Problem(text) => self.say(text.clone(), true, cx),
            Said::Note(text) => self.say(text.clone(), false, cx),
        }
        cx.notify();
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        if let Some(board) = self.board().filter(|board| board.read(cx).show.is_some()) {
            return div().size_full().relative().bg(c.panel).text_color(c.text).font_family(FONT).child(crate::pointer::fresh()).child(board);
        }
        let saved = &book(cx).read(cx).saved;
        let (side, wide) = (saved.side, saved.side_width);
        let ready = book(cx).read(cx).vault.is_some();
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .pb(px(8.))
            .pr(px(8.))
            .when(!side, |body| body.pl(px(8.)))
            .when(side, |body| body.child(div().w(px(wide)).h_full().flex_none().child(self.side.clone())).child(self.grip(cx)))
            .child(self.panes(&c, cx));
        div()
            .size_full()
            .relative()
            .child(crate::pointer::fresh())
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::menu_key))
            .on_key_down(cx.listener(Self::key))
            .child(self.header(ready, window, cx))
            .map(|page| if ready { page.child(body) } else { page.child(self.welcome.clone()) })
            .children(self.covers(&c, cx))
    }
}
