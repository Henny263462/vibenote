use super::Ask;
use super::import::Import;
use super::learn::Learn;
use super::menu::Entry;
use super::palette::Palette;
use super::press::Press;
use super::trash::Trash;
use super::window::Main;
use crate::book::book;
use crate::commands::match_keys;
use gpui::{Context, Entity, KeyDownEvent, SharedString, Window, prelude::*};
use std::time::Duration;
use vibenote_core::page::Page;
use vibenote_core::vault::Form;

impl Main {
    pub fn say(&mut self, text: impl Into<SharedString>, bad: bool, cx: &mut Context<Self>) {
        let fade = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(if bad { 8 } else { 4 })).await;
            let _ = this.update(cx, |main: &mut Self, cx| {
                main.toast = None;
                cx.notify();
            });
        });
        self.toast = Some((text.into(), bad, fade));
        cx.notify();
    }

    pub(super) fn lay_over<V: gpui::Render + gpui::EventEmitter<Ask>>(&mut self, view: Entity<V>, window: &mut Window, cx: &mut Context<Self>) {
        let watch = cx.subscribe_in(&view, window, |main, _, ask: &Ask, window, cx| {
            let aside = main.aside;
            main.shut_over(window, cx);
            main.aside = aside;
            main.ask(ask, window, cx);
            main.aside = false;
        });
        self.menu = None;
        self.over = Some((view.into(), watch));
        cx.notify();
    }

    pub fn shut_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.over.take().is_some() {
            self.aside = false;
            self.refocus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn refocus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.board().map_or(self.focus.clone(), |board| board.read(cx).focus.clone());
        window.focus(&focus, cx);
    }

    pub fn palette(&mut self, build: fn(&mut Window, &mut Context<Palette>) -> Palette, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| build(window, cx));
        self.lay_over(view, window, cx);
    }

    pub fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if book(cx).read(cx).vault.is_some() {
            let view = cx.new(Import::new);
            window.focus(&self.focus, cx);
            self.lay_over(view, window, cx);
        }
    }

    pub(super) fn print(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.board().filter(|board| board.read(cx).page.path == path);
        let page = open.map(|board| {
            board.update(cx, |board, cx| board.save(cx));
            board.read(cx).page.clone()
        });
        let whole = book(cx).read(cx).tree.find(&path).is_some_and(|node| node.form == Form::Folder);
        let page = page.or_else(|| Page::load(book(cx).read(cx).vault.as_ref()?, &path).ok()).filter(|_| !whole);
        let view = cx.new(|cx| Press::new(path, page, window, cx));
        window.focus(&self.focus, cx);
        self.lay_over(view, window, cx);
    }

    pub(super) fn learn(&mut self, path: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.save_boards(cx);
        let view = cx.new(|cx| Learn::new(path.as_deref(), window, cx));
        self.lay_over(view, window, cx);
    }

    pub(super) fn people(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| super::sync::People::new(window, cx));
        window.focus(&self.focus, cx);
        if std::env::var_os("VIBENOTE_DRIVE").is_none() {
            window.activate_window();
        }
        self.lay_over(view, window, cx);
    }

    pub fn trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(Trash::new);
        window.focus(&self.focus, cx);
        self.lay_over(view, window, cx);
    }

    pub(super) fn menu_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_mut().filter(|_| !event.keystroke.modifiers.modified()) else { return };
        match event.keystroke.key.as_str() {
            "escape" => self.menu = None,
            "down" => menu.step(true),
            "up" => menu.step(false),
            "enter" => {
                let Some(act) = menu.mark.and_then(|mark| menu.entries[mark].act().cloned()) else { return };
                if matches!(menu.mark.map(|mark| &menu.entries[mark]), Some(Entry::Row { .. })) {
                    self.menu = None;
                }
                act(self, window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.prefer_character_input {
            return;
        }
        if event.keystroke.key == "escape" {
            if self.menu.take().is_some() {
                return cx.notify();
            }
            return self.shut_over(window, cx);
        }
        if self.over.is_some() || book(cx).read(cx).vault.is_none() {
            return;
        }
        let Some(id) = match_keys(&event.keystroke, &book(cx).read(cx).saved.keys) else { return };
        self.run(id, window, cx);
        cx.stop_propagation();
    }
}
