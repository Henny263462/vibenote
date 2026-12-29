use super::Ask;
use super::import::Import;
use super::menu::Entry;
use super::palette::Palette;
use super::trash::Trash;
use super::window::Main;
use crate::book::book;
use crate::commands::match_keys;
use gpui::{Context, Entity, KeyDownEvent, SharedString, Window, prelude::*};
use std::time::Duration;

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
            main.shut_over(window, cx);
            main.ask(ask, window, cx);
        });
        self.menu = None;
        self.over = Some((view.into(), watch));
        cx.notify();
    }

    pub fn shut_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.over.take().is_some() {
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
