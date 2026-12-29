use super::{Board, Place, Suggest, Tool};
use gpui::{Context, KeyDownEvent, KeyUpEvent, Window};

impl Board {
    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.prefer_character_input || !self.focus.is_focused(window) {
            return;
        }
        if self.show.is_some() {
            let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
            if !(held.alt && key == "f4") {
                self.show_key(if held.control || held.alt { "" } else { key }, cx);
                cx.stop_propagation();
            }
            return;
        }
        if self.maker_key(event, cx) {
            return cx.stop_propagation();
        }
        let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if self.suggest.is_some() && !held.control && !held.alt && self.suggest_key(key, cx) {
            return cx.stop_propagation();
        }
        let taken = if self.edit.is_some() { self.write_key(key, held, cx) } else { self.free_key(key, held, window, cx) };
        if taken {
            cx.stop_propagation();
        }
    }

    pub(super) fn key_up(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "space" && std::mem::take(&mut self.space) {
            cx.notify();
        }
    }

    fn write_key(&mut self, key: &str, held: gpui::Modifiers, cx: &mut Context<Self>) -> bool {
        if held.alt && matches!(key, "up" | "down") {
            self.alter(false, cx, |buffer| buffer.move_lines(key == "down"));
            return true;
        }
        if held.alt || held.platform {
            return false;
        }
        let (keep, word) = (held.shift, held.control);
        let title = self.edit.as_ref().is_some_and(|edit| edit.place == Place::Title);
        match key {
            "left" => self.alter(false, cx, |buffer| if word { buffer.word_left(keep) } else { buffer.left(keep) }),
            "right" => self.alter(false, cx, |buffer| if word { buffer.word_right(keep) } else { buffer.right(keep) }),
            "home" if word => self.alter(false, cx, |buffer| buffer.go(0, keep)),
            "end" if word => self.alter(false, cx, |buffer| buffer.go(buffer.text.len(), keep)),
            "home" => self.line_edge(false, keep, cx),
            "end" => self.line_edge(true, keep, cx),
            "up" | "down" if !word => self.step(key == "down", keep, 1, cx),
            "pageup" | "pagedown" => {
                let rows = (self.area.size.height.as_f32() / (26. * self.view.zoom)) as usize;
                self.step(key == "pagedown", keep, rows.max(2), cx);
            }
            "enter" if title => {
                self.finish_title(cx);
                self.begin_text(cx);
            }
            "tab" if title => {
                self.finish_title(cx);
                self.begin_text(cx);
            }
            "enter" if !word => {
                if let Some(head) = self.edit.as_ref().filter(|edit| edit.buffer.is_empty()).map(|edit| edit.buffer.head) {
                    self.work_out(head, cx);
                }
                self.alter(false, cx, |buffer| buffer.enter(keep));
            }
            "tab" if !word => self.alter(false, cx, |buffer| buffer.tab(keep)),
            "backspace" => self.alter(true, cx, |buffer| buffer.backspace(word)),
            "delete" => self.alter(true, cx, |buffer| buffer.delete(word)),
            "escape" => {
                let id = self.edit.as_ref().and_then(|edit| if let Place::Item(id) = &edit.place { Some(id.clone()) } else { None });
                self.finish(cx);
                if let Some(id) = id.filter(|id| !self.page.is_main(id) && self.page.item(id).is_some()) {
                    self.pick_item(&id, false, cx);
                }
            }
            _ => return false,
        }
        true
    }

    fn free_key(&mut self, key: &str, held: gpui::Modifiers, _: &mut Window, cx: &mut Context<Self>) -> bool {
        if held.control || held.alt || held.platform {
            return false;
        }
        let far = if held.shift { 24. } else { 2. };
        let picked = !self.picked.is_empty();
        match key {
            "delete" | "backspace" if picked => self.delete_picked(cx),
            "left" if picked => self.nudge([-far, 0.], cx),
            "right" if picked => self.nudge([far, 0.], cx),
            "up" if picked => self.nudge([0., -far], cx),
            "down" if picked => self.nudge([0., far], cx),
            "up" | "down" | "pageup" | "pagedown" => {
                let step = if key.starts_with("page") { self.area.size.height * 0.85 } else { gpui::px(72.) };
                let by = if key.ends_with("up") { step } else { -step };
                self.scroll(gpui::point(gpui::px(0.), by), cx);
            }
            "home" => {
                self.view.at[1] = f32::MIN;
                self.hold();
                cx.notify();
            }
            "escape" if self.drag.is_some() => {
                self.drag = None;
                cx.notify();
            }
            "escape" if self.find.is_some() => self.close_find(cx),
            "escape" if picked => {
                self.picked.clear();
                cx.notify();
            }
            "escape" => self.choose(Tool::Point, cx),
            "enter" if self.picked.items.len() == 1 => {
                let id = self.picked.items.iter().next().cloned().unwrap_or_default();
                self.start(Place::Item(id), usize::MAX, cx);
            }
            "enter" => self.begin_text(cx),
            "space" => {
                self.space = true;
                cx.notify();
            }
            _ => return false,
        }
        true
    }

    fn line_edge(&mut self, end: bool, keep: bool, cx: &mut Context<Self>) {
        self.alter(false, cx, |buffer| if end { buffer.end(keep) } else { buffer.home(keep) });
    }

    fn step(&mut self, down: bool, keep: bool, times: usize, cx: &mut Context<Self>) {
        let Some(edit) = &self.edit else { return };
        let title = edit.place == Place::Title;
        let Some(laid) = self.sheets.get(Self::sheet_key(&edit.place)) else { return };
        let mut at = edit.buffer.head;
        let goal = edit.goal.unwrap_or_else(|| laid.sheet.caret(at).left());
        let mut ended = false;
        for _ in 0..times {
            match laid.sheet.step(at, down, goal) {
                Some(next) if next != at => at = next,
                _ => {
                    ended = true;
                    break;
                }
            }
        }
        if ended && times == 1 {
            if title && down {
                self.finish_title(cx);
                return self.begin_text(cx);
            }
            if down && edit.buffer.text.trim_end().ends_with(vibenote_core::markdown::CLOSE) && !keep {
                return self.alter(false, cx, |buffer| {
                    if !buffer.below() {
                        buffer.go(buffer.text.len(), false);
                    }
                });
            }
            at = if down { edit.buffer.text.len() } else { 0 };
        }
        self.alter(false, cx, |buffer| buffer.go(at, keep));
        if let Some(edit) = &mut self.edit {
            edit.goal = Some(goal);
        }
    }

    fn suggest_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(Suggest { list, at, .. }) = &mut self.suggest else { return false };
        match key {
            "down" => *at = (*at + 1) % list.len().max(1),
            "up" => *at = (*at + list.len().max(1) - 1) % list.len().max(1),
            "enter" | "tab" => {
                let index = *at;
                self.accept(index, cx);
            }
            "escape" => self.suggest = None,
            _ => return false,
        }
        cx.notify();
        true
    }
}
