use super::{Board, Place};
use gpui::{Bounds, Context, KeyDownEvent, Pixels, Point, px};
use std::cell::Cell;
use std::rc::Rc;
use vibenote_core::math::{Editor, Found, around};

pub const LETTERS: f32 = 23.;

pub struct Maker {
    pub editor: Editor,
    pub found: Found,
    pub tab: usize,
    pub stage: Rc<Cell<Bounds<Pixels>>>,
    pub scale: f32,
}

pub fn hole(on: bool) -> String {
    format!("\\textcolor{{{}}}{{\\square}}", if on { "#f68330" } else { "#9aa0a8" })
}

impl Board {
    pub fn make_formula(&mut self, display: bool, cx: &mut Context<Self>) {
        self.close_maker(cx);
        if self.edit.as_ref().is_none_or(|edit| edit.place == Place::Title) {
            self.begin_text(cx);
        }
        let Some(edit) = &self.edit else { return };
        if let Some(found) = around(&edit.buffer.text, edit.buffer.head) {
            return self.open_maker(found, cx);
        }
        let chosen = edit.buffer.selected().replace('\n', " ");
        let mut editor = Editor::new(if chosen.contains('\\') { &chosen } else { "" });
        if !chosen.contains('\\') {
            editor.write(chosen.trim());
            editor.settle();
        }
        let (latex, start) = (editor.latex(), edit.buffer.range().start);
        self.alter(false, cx, |buffer| {
            if display {
                buffer.insert("");
                buffer.put_block(&format!("$$\n{latex}\n$$"), 3);
            } else {
                buffer.insert(&format!("${latex}$"));
            }
        });
        let Some(edit) = &self.edit else { return };
        let end = start + latex.len() + 2;
        let found = if display { around(&edit.buffer.text, edit.buffer.head) } else { None };
        let found = found.unwrap_or(Found { whole: start..end, inner: start + 1..end - 1, display: false });
        self.open_maker(found, cx);
        if let Some(maker) = &mut self.maker {
            maker.editor = editor;
        }
    }

    pub fn open_maker(&mut self, found: Found, cx: &mut Context<Self>) {
        let Some(edit) = &self.edit else { return };
        let editor = Editor::new(&edit.buffer.text[found.inner.clone()]);
        self.suggest = None;
        self.maker = Some(Maker { editor, found, tab: 0, stage: Rc::default(), scale: 1. });
        cx.notify();
    }

    pub fn close_maker(&mut self, cx: &mut Context<Self>) {
        if let Some(maker) = &mut self.maker
            && maker.editor.settle()
        {
            self.sync_maker(cx);
        }
        let Some(maker) = self.maker.take() else { return };
        let empty = maker.editor.root.is_empty();
        let whole = maker.found.whole;
        self.alter(false, cx, |buffer| {
            if empty {
                buffer.replace(whole.clone(), "");
            }
            let end = if empty { whole.start } else { whole.end };
            let below = maker.found.display && !empty;
            if below && end == buffer.text.len() {
                buffer.replace(end..end, "\n");
            }
            buffer.go(end + below as usize, false);
        });
        self.suggest = None;
    }

    fn sync_maker(&mut self, cx: &mut Context<Self>) {
        let Some(maker) = &mut self.maker else { return };
        let (latex, found) = (maker.editor.latex(), maker.found.clone());
        let Some(edit) = &self.edit else { return };
        let old = &edit.buffer.text[found.inner.clone()];
        let pad = if found.display && old.trim().is_empty() && old.contains('\n') { "\n" } else { "" };
        if old == latex {
            return cx.notify();
        }
        let new = format!("{pad}{latex}{pad}");
        maker.found.inner = found.inner.start + pad.len()..found.inner.start + pad.len() + latex.len();
        maker.found.whole.end = found.whole.end + new.len() - found.inner.len();
        self.alter(true, cx, |buffer| buffer.replace(found.inner, &new));
        self.suggest = None;
    }

    pub fn with_maker(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&mut Editor)) {
        if let Some(maker) = &mut self.maker {
            work(&mut maker.editor);
            self.lit = true;
            self.sync_maker(cx);
        }
    }

    pub(super) fn maker_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(maker) = &mut self.maker else { return false };
        let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if held.control || held.alt || held.platform {
            return false;
        }
        let editor = &mut maker.editor;
        let stays = match key {
            "left" => editor.step(false, held.shift),
            "right" => editor.step(true, held.shift),
            "up" | "down" => editor.rise(key == "down") || true,
            "home" | "end" => {
                editor.edge(key == "end");
                true
            }
            "tab" => {
                editor.settle();
                editor.tab(held.shift)
            }
            "backspace" | "delete" => editor.erase(key == "delete") || !editor.root.is_empty(),
            "enter" if editor.in_table() => {
                editor.grow(false);
                true
            }
            "enter" | "escape" => false,
            _ => return false,
        };
        self.lit = true;
        self.sync_maker(cx);
        if !stays {
            self.close_maker(cx);
        }
        true
    }

    pub(super) fn maker_run(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(maker) = &mut self.maker else { return false };
        match id {
            "edit.all" => {
                maker.editor.all();
                cx.notify();
            }
            "edit.copy" | "edit.cut" => {
                let chosen = maker.editor.taken(id == "edit.cut");
                if !chosen.is_empty() {
                    crate::pocket::text(chosen, cx);
                }
                self.sync_maker(cx);
            }
            "edit.paste" | "edit.paste.plain" => {
                let text = crate::pocket::take(cx).and_then(|item| item.text()).unwrap_or_default();
                let text = text.trim().trim_matches('$').trim().replace(['\r', '\n'], " ");
                self.with_maker(cx, |editor| if text.contains(['\\', '{']) { editor.put(&text) } else { editor.write(&text) });
            }
            "edit.undo" | "edit.redo" => {
                let at = maker.found.inner.start;
                self.undo(id == "edit.undo", cx);
                self.maker = None;
                let found = self.edit.as_ref().and_then(|edit| around(&edit.buffer.text, at));
                if let Some(found) = found {
                    self.open_maker(found, cx);
                }
            }
            _ => {
                self.close_maker(cx);
                return false;
            }
        }
        true
    }

    pub(super) fn click_maker(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(maker) = &mut self.maker else { return };
        let area = maker.stage.get();
        let scale = maker.scale;
        let far = |mark: &Bounds<Pixels>| {
            let x = (mark.left() * scale + area.left() - at.x).as_f32().abs();
            let (top, bottom) = (mark.top() * scale + area.top(), mark.bottom() * scale + area.top());
            let y = (top - at.y).max(at.y - bottom).max(px(0.)).as_f32();
            x + y * 2.5
        };
        let editor = &maker.editor;
        let spots = editor.places().into_iter().filter_map(|place| {
            let mark = crate::formula::marks(&editor.shown(&[&place], &hole), px(LETTERS)).into_iter().next()?;
            Some((far(&mark), place))
        });
        if let Some((_, place)) = spots.min_by(|a, b| a.0.total_cmp(&b.0)) {
            maker.editor.go(place);
        }
        self.lit = true;
        cx.notify();
    }

    pub fn formula_at(&self, id: &str, at: Point<Pixels>) -> Option<Found> {
        let place = Place::Item(id.to_string());
        let (origin, laid) = (self.origin(&place)?, self.sheets.get(id)?);
        let local = at - self.dot(origin);
        let index = laid.sheet.at(local);
        let found = around(self.page.text(self.page.item(id)?)?, index)?;
        let chunk = laid.sheet.chunks.iter().find(|chunk| chunk.area.contains(&local))?;
        let head = self.edit.as_ref().filter(|edit| edit.place == place).map(|edit| edit.buffer.head);
        let open = self.maker.is_none() && head.is_some_and(|head| chunk.src.start <= head && head <= chunk.src.end);
        let hit = match &chunk.text {
            None => found.display,
            Some(_) => !found.display && matches!(laid.sheet.target(local), Some(vibenote_core::markdown::Target::Math(_))),
        };
        (hit && !open).then_some(found)
    }
}
