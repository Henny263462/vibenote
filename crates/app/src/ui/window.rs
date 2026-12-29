use super::Ask;
use super::graph::Net;
use super::menu::Menu;
use super::panel::Panel;
use super::side::Side;
use super::welcome::Welcome;
use crate::board::{Board, Said, View};
use crate::book::{Book, Told, book};
use crate::theme::{self, FONT, colors};
use gpui::{AnyView, Context, Entity, FocusHandle, SharedString, Subscription, Task, Window, div, prelude::*, px};
use std::collections::HashMap;
use vibenote_core::page::Page;

pub enum Tab {
    Page(Entity<Board>, #[allow(dead_code)] Subscription),
    Net(Entity<Net>, #[allow(dead_code)] Subscription),
}

pub struct Main {
    pub(super) focus: FocusHandle,
    pub(super) side: Entity<Side>,
    pub(super) panel: Entity<Panel>,
    welcome: Entity<Welcome>,
    pub(super) tabs: Vec<Tab>,
    pub(super) active: Option<usize>,
    pub(super) menu: Option<Menu>,
    pub(super) over: Option<(AnyView, Subscription)>,
    pub(super) toast: Option<(SharedString, bool, Task<()>)>,
    pub(super) shut: Vec<String>,
    pub(super) trail: Vec<String>,
    pub(super) step: usize,
    pub(super) views: HashMap<String, View>,
    _watch: Vec<Subscription>,
}

impl Main {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (side, panel, welcome) = (cx.new(|cx| Side::new(window, cx)), cx.new(Panel::new), cx.new(|cx| Welcome::new(window, cx)));
        let shelf = book(cx);
        let watch = vec![
            cx.subscribe_in(&shelf, window, Self::hear),
            cx.observe(&shelf, |_, _, cx| cx.notify()),
            cx.subscribe_in(&side, window, |main, _, ask: &Ask, window, cx| main.ask(ask, window, cx)),
            cx.subscribe_in(&panel, window, |main, _, ask: &Ask, window, cx| main.ask(ask, window, cx)),
            cx.observe_window_appearance(window, |_, window, cx| {
                let look = book(cx).read(cx).saved.look;
                theme::apply(look, window, cx);
            }),
            cx.observe_window_activation(window, |main, window, cx| {
                if !window.is_window_active() {
                    main.save_all(window, cx);
                }
            }),
        ];
        let mut main = Self {
            focus: cx.focus_handle(),
            side,
            panel,
            welcome,
            tabs: Vec::new(),
            active: None,
            menu: None,
            over: None,
            toast: None,
            shut: Vec::new(),
            trail: Vec::new(),
            step: 0,
            views: HashMap::new(),
            _watch: watch,
        };
        main.restore(window, cx);
        main
    }

    fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.tabs, self.active, self.trail, self.step) = (Vec::new(), None, Vec::new(), 0);
        self.shut.clear();
        self.views.clear();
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
        }
        let focus = self.focus.clone();
        if self.tabs.is_empty() {
            window.focus(&focus, cx);
        }
    }

    fn hear(&mut self, _: &Entity<Book>, told: &Told, window: &mut Window, cx: &mut Context<Self>) {
        match told {
            Told::Opened => self.restore(window, cx),
            Told::Moved(moved) => {
                self.trail.iter_mut().chain(&mut self.shut).for_each(|path| *path = vibenote_core::index::follow(path, moved));
                let board = self.board();
                self.side.update(cx, |side, cx| side.moved(moved, board, cx));
                self.remember(cx);
            }
            Told::Gone(path) => {
                let inside = |other: &str| other == path || other.strip_prefix(path.as_str()).is_some_and(|rest| rest.starts_with('/'));
                while let Some(index) = self.tabs.iter().position(|tab| matches!(tab, Tab::Page(board, _) if inside(&board.read(cx).page.path))) {
                    self.drop_tab(index, window, cx);
                }
                self.trail.retain(|other| !inside(other));
                self.step = self.step.min(self.trail.len().saturating_sub(1));
            }
            Told::Problem(text) => self.say(text.clone(), true, cx),
            Told::Touched(_) => {}
        }
        cx.notify();
    }

    pub fn board(&self) -> Option<Entity<Board>> {
        match self.tabs.get(self.active?)? {
            Tab::Page(board, _) => Some(board.clone()),
            Tab::Net(..) => None,
        }
    }

    pub fn open(&mut self, path: &str, fresh: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Board>> {
        let open = self.tabs.iter().position(|tab| matches!(tab, Tab::Page(board, _) if board.read(cx).page.path == path));
        if let Some(index) = open {
            self.show(Some(index), window, cx);
            return self.board();
        }
        let vault = book(cx).read(cx).vault.clone()?;
        let page = match Page::load(&vault, path) {
            Ok(page) => page,
            Err(error) => {
                self.say(format!("„{path}“ lässt sich nicht öffnen: {error:#}"), true, cx);
                return None;
            }
        };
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
        self.panel.update(cx, |panel, cx| panel.follow(board.clone(), cx));
        self.side.update(cx, |side, cx| side.follow(board, cx));
        self.remember(cx);
        cx.notify();
    }

    fn remember(&mut self, cx: &mut Context<Self>) {
        let pages: Vec<(usize, String)> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| match tab {
                Tab::Page(board, _) => Some((index, board.read(cx).page.path.clone())),
                Tab::Net(..) => None,
            })
            .collect();
        let active = pages.iter().position(|(index, _)| Some(*index) == self.active);
        book(cx).update(cx, |book, cx| {
            if book.vault.is_some() {
                let desk = book.saved.desk();
                (desk.tabs, desk.active) = (pages.into_iter().map(|(_, path)| path).collect(), active);
                book.keep(cx);
            }
        });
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
            Said::Follow(target, fresh) => self.follow(target.clone(), *fresh, window, cx),
            Said::Run(id) => self.run(id, window, cx),
            Said::Rename(name) => {
                let path = board.read(cx).page.path.clone();
                self.rename(&path, name, cx);
            }
            Said::Menu(at) => self.menu = Some(self.board_menu(*at, board, cx)),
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
        let saved = &book(cx).read(cx).saved;
        let (side, panel, wide) = (saved.side, saved.panel, saved.side_width);
        let ready = book(cx).read(cx).vault.is_some();
        let content = match self.active.and_then(|index| self.tabs.get(index)) {
            Some(Tab::Page(board, _)) => board.clone().into_any_element(),
            Some(Tab::Net(net, _)) => net.clone().into_any_element(),
            None => self.blank(&c, cx).into_any_element(),
        };
        let middle = div().flex_1().min_w_0().h_full().rounded(px(10.)).border_1().border_color(c.line).overflow_hidden().bg(c.panel).child(content);
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .pb(px(8.))
            .pr(px(8.))
            .when(!side, |body| body.pl(px(8.)))
            .when(side, |body| body.child(div().w(px(wide)).h_full().flex_none().child(self.side.clone())).child(self.grip(cx)))
            .child(middle)
            .when(panel, |body| body.child(div().w(px(272.)).h_full().flex_none().pl(px(8.)).child(self.panel.clone())));
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.header(ready, window, cx))
            .map(|page| if ready { page.child(body) } else { page.child(self.welcome.clone()) })
            .children(self.covers(&c, cx))
    }
}
