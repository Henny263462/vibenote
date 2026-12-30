use super::menu::{Entry, Menu};
use super::palette::Palette;
use super::tabs::{Bar, Moved};
use super::window::{Main, Tab};
use crate::board::Board;
use crate::book::book;
use crate::theme::Colors;
use gpui::{AnyElement, Context, Div, DragMoveEvent, Entity, EntityId, Pixels, Point, Stateful, Window, div, prelude::*, px, relative};
use vibenote_lang::t;

impl Tab {
    pub(super) fn id(&self) -> EntityId {
        match self {
            Self::Page(board, _) => board.entity_id(),
            Self::Net(net, _) => net.entity_id(),
            Self::Tasks(tasks, _) => tasks.entity_id(),
        }
    }

    fn view(&self) -> AnyElement {
        match self {
            Self::Page(board, _) => board.clone().into_any_element(),
            Self::Net(net, _) => net.clone().into_any_element(),
            Self::Tasks(tasks, _) => tasks.clone().into_any_element(),
        }
    }
}

impl Main {
    pub(super) fn place_of(&self, id: EntityId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
    }

    pub(super) fn both(&self) -> Option<[usize; 2]> {
        let [left, right] = self.pair?;
        Some([self.place_of(left)?, self.place_of(right)?])
    }

    fn other(&self) -> Option<usize> {
        self.both()?.into_iter().find(|index| Some(*index) != self.active)
    }

    pub(super) fn settle(&mut self) {
        let old = std::mem::replace(&mut self.now, self.active.map(|index| self.tabs[index].id()));
        let (Some(mut pair), Some(now)) = (self.pair, self.now) else { return self.pair = None };
        if !pair.contains(&now) {
            let gone = pair.iter().position(|id| self.place_of(*id).is_none());
            let slot = gone.or(pair.iter().position(|id| Some(*id) == old)).unwrap_or(1);
            pair[slot] = now;
        }
        self.pair = Some(pair).filter(|pair| pair.iter().all(|id| self.place_of(*id).is_some()));
    }

    pub(super) fn remember(&mut self, cx: &mut Context<Self>) {
        let pages: Vec<(usize, String)> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| match tab {
                Tab::Page(board, _) => Some((index, board.read(cx).page.path.clone())),
                _ => None,
            })
            .collect();
        let place = |wanted: usize| pages.iter().position(|(index, _)| *index == wanted);
        let active = self.active.and_then(place);
        let pair = self.both().and_then(|[left, right]| Some([place(left)?, place(right)?]));
        book(cx).update(cx, |book, cx| {
            if book.vault.is_some() {
                let desk = book.saved.desk();
                (desk.tabs, desk.active, desk.pair) = (pages.into_iter().map(|(_, path)| path).collect(), active, pair);
                book.keep(cx);
            }
        });
    }

    pub(super) fn aim_page(&mut self) {
        let net = !matches!(self.active.map(|index| &self.tabs[index]), Some(Tab::Page(..)));
        if let Some(other) = self.other().filter(|other| net && matches!(self.tabs[*other], Tab::Page(..))) {
            (self.active, self.now) = (Some(other), Some(self.tabs[other].id()));
        }
    }

    pub(super) fn beside(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Board>> {
        let old = self.now;
        if let Some(other) = self.other() {
            (self.active, self.now) = (Some(other), Some(self.tabs[other].id()));
        }
        let board = self.open(path, true, window, cx);
        if let (None, Some(old), Some(now)) = (self.pair, old, self.now) {
            self.pair = (old != now).then_some([old, now]);
            self.remember(cx);
        }
        board
    }

    pub(super) fn dock(&mut self, id: EntityId, right: bool, window: &mut Window, cx: &mut Context<Self>) {
        let slot = right as usize;
        let mate = match self.pair {
            Some(pair) if pair.contains(&id) => pair.into_iter().find(|other| *other != id),
            Some(pair) => Some(pair[1 - slot]),
            None => self.now.filter(|now| *now != id).or_else(|| self.tabs.iter().map(Tab::id).find(|other| *other != id)),
        };
        let Some(mate) = mate else { return };
        self.pair = Some(if right { [mate, id] } else { [id, mate] });
        self.show(self.place_of(id), window, cx);
    }

    pub(super) fn flip_pair(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pair.take().is_some() {
            return self.remember(cx);
        }
        let Some(now) = self.now else { return };
        let path_of = |tab: &Tab| match tab {
            Tab::Page(board, _) => Some(board.read(cx).page.path.clone()),
            _ => None,
        };
        let others: Vec<_> = self.tabs.iter().filter(|tab| tab.id() != now).map(|tab| (tab.id(), path_of(tab))).collect();
        let last = self.trail.iter().rev().find_map(|path| others.iter().find(|(_, other)| other.as_ref() == Some(path)));
        match last.or(others.first()).map(|(id, _)| *id) {
            Some(id) => {
                self.pair = Some([now, id]);
                self.remember(cx);
            }
            None => {
                self.palette(Palette::beside, window, cx);
                self.aside = true;
            }
        }
    }

    pub(super) fn hop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(other) = self.other() {
            self.show(Some(other), window, cx);
        }
    }

    pub(super) fn tab_menu(&self, at: Point<Pixels>, id: EntityId) -> Menu {
        let paired = self.pair.is_some_and(|pair| pair.contains(&id));
        let mut entries = Vec::new();
        if paired {
            entries.push(Entry::new("twin", t("End side by side"), |main, window, cx| main.flip_pair(window, cx)));
        } else if self.tabs.len() > 1 {
            entries.push(Entry::new("twin", t("Open beside"), move |main, window, cx| main.dock(id, true, window, cx)));
        }
        entries.push(Entry::new("x", t("Close tab"), move |main, window, cx| {
            if let Some(index) = main.place_of(id) {
                main.close(index, window, cx);
            }
        }));
        if self.tabs.len() > 1 {
            entries.push(Entry::new("x", t("Close all other tabs"), move |main, window, cx| {
                while let Some(index) = main.tabs.iter().position(|tab| tab.id() != id) {
                    main.close(index, window, cx);
                }
            }));
        }
        Menu::new(at, entries)
    }

    fn pane(&self, index: usize, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.active == Some(index);
        let line = if on { c.main.alpha(0.6) } else { c.line };
        sheet(c).id(("pane", index)).border_color(line).child(self.tabs[index].view()).capture_any_mouse_down(cx.listener(
            move |main, _, window, cx| {
                if main.active != Some(index) && index < main.tabs.len() {
                    main.show(Some(index), window, cx);
                }
            },
        ))
    }

    pub(super) fn panes(&self, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        struct Pull;
        let shown: Vec<_> = self.both().map_or_else(|| self.active.into_iter().collect(), Vec::from);
        for (index, tab) in self.tabs.iter().enumerate() {
            if let Tab::Page(board, _) = tab {
                board.update(cx, |board, cx| board.set_visible(shown.contains(&index), cx));
            }
        }
        let share = book(cx).read(cx).saved.share.clamp(0.2, 0.8);
        let row = div().id("panes").relative().flex_1().min_w_0().h_full().flex();
        let row = match (self.both(), self.active.and_then(|index| self.tabs.get(index))) {
            (Some([left, right]), _) => {
                let line = c.main;
                let grip = div()
                    .id("share")
                    .w(px(8.))
                    .h_full()
                    .flex_none()
                    .flex()
                    .justify_center()
                    .cursor_col_resize()
                    .group("share")
                    .child(div().w(px(2.)).h_full().rounded_full().group_hover("share", move |style| style.bg(line)))
                    .on_drag(Pull, |_, _, _, cx| cx.new(|_| Bar))
                    .on_click(cx.listener(|_, event: &gpui::ClickEvent, _, cx| {
                        if event.click_count() == 2 {
                            book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.share = 0.5));
                        }
                    }));
                row.child(self.pane(left, c, cx).flex_none().w(relative(share))).child(grip).child(self.pane(right, c, cx).flex_1()).on_drag_move(
                    cx.listener(|_, event: &DragMoveEvent<Pull>, _, cx| {
                        let share = (event.event.position.x - event.bounds.left()) / event.bounds.size.width;
                        book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.share = share.clamp(0.2, 0.8)));
                    }),
                )
            }
            (None, Some(tab)) => row.child(sheet(c).flex_1().child(tab.view())),
            (None, None) => row.child(sheet(c).flex_1().child(self.blank(c, cx))),
        };
        let glow = self.half.filter(|_| cx.has_active_drag() && self.tabs.len() > 1).map(|right| {
            let half = div().absolute().top_0().bottom_0().w(relative(0.5)).rounded(px(10.)).bg(c.main.alpha(0.14)).border_2().border_color(c.main);
            if right { half.right_0() } else { half.left_0() }
        });
        row.children(glow)
            .on_drag_move(cx.listener(|main, event: &DragMoveEvent<Moved>, _, cx| {
                let at = event.event.position;
                let half = event.bounds.contains(&at).then(|| at.x > event.bounds.center().x);
                if main.half != half {
                    main.half = half;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|main, moved: &Moved, window, cx| {
                if let Some((right, id)) = main.half.take().zip(main.tabs.get(moved.0).map(Tab::id)) {
                    main.dock(id, right, window, cx);
                }
            }))
    }
}

fn sheet(c: &Colors) -> Div {
    div().min_w_0().h_full().rounded(px(10.)).border_1().border_color(c.line).overflow_hidden().bg(c.panel)
}
