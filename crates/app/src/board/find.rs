use super::Board;
use crate::theme::Colors;
use crate::ui::widgets::{card, icon, small_icon, tip};
use gpui::{Bounds, Context, Div, Entity, Focusable, Hsla, KeyDownEvent, Pixels, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use std::collections::BTreeMap;
use std::ops::Range;
use vibenote_core::model::Kind;
use vibenote_core::text::{find, swap};
use vibenote_lang::{t, tf};

pub struct Find {
    query: Entity<InputState>,
    new: Entity<InputState>,
    swaps: bool,
    found: Vec<(String, Range<usize>)>,
    now: usize,
    _watch: Subscription,
}

impl Board {
    pub fn open_find(&mut self, swaps: bool, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.edit.as_ref().map(|edit| edit.buffer.selected().to_string()).filter(|text| !text.is_empty() && !text.contains('\n'));
        if self.find.is_none() {
            let query = cx.new(|cx| InputState::new(window, cx).placeholder(t("Find on this page")));
            let new = cx.new(|cx| InputState::new(window, cx).placeholder(t("Replace with")));
            let watch = cx.subscribe(&query, |board, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    board.look_for(cx);
                    board.next_found(0, cx);
                }
            });
            self.find = Some(Find { query, new, swaps, found: Vec::new(), now: 0, _watch: watch });
        }
        let Some(search) = &mut self.find else { return };
        search.swaps = swaps;
        search.query.clone().update(cx, |query, cx| {
            if let Some(text) = chosen {
                query.set_value(text, window, cx);
            }
            query.focus(window, cx);
            query.select_all(window, cx);
        });
        cx.notify();
    }

    pub fn close_find(&mut self, cx: &mut Context<Self>) {
        self.find = None;
        cx.notify();
    }

    pub(super) fn look_for(&mut self, cx: &mut Context<Self>) {
        let Some(search) = &mut self.find else { return };
        let query = search.query.read(cx).value().to_string();
        let mut texts: Vec<_> = self.page.layout.items.iter().filter(|item| item.kind == Kind::Text).collect();
        texts.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        let hits = |item: &&vibenote_core::model::Item| self.page.text(item).map(|text| find(text, &query)).unwrap_or_default();
        search.found = texts.iter().flat_map(|item| hits(item).into_iter().map(|range| (item.id.clone(), range))).collect();
        search.now = search.now.min(search.found.len().saturating_sub(1));
    }

    fn next_found(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(search) = self.find.as_mut().filter(|search| !search.found.is_empty()) else { return };
        search.now = (search.now as isize + by).rem_euclid(search.found.len() as isize) as usize;
        let (id, range) = &search.found[search.now];
        self.glance = Some((id.clone(), range.start));
        cx.notify();
    }

    fn swap_found(&mut self, all: bool, cx: &mut Context<Self>) {
        let Some(search) = &self.find else { return };
        let new = search.new.read(cx).value().to_string();
        let chosen = if all { &search.found[..] } else { search.found.get(search.now..search.now + 1).unwrap_or_default() };
        let mut hits: BTreeMap<String, Vec<Range<usize>>> = BTreeMap::new();
        chosen.iter().for_each(|(id, range)| hits.entry(id.clone()).or_default().push(range.clone()));
        if hits.is_empty() {
            return;
        }
        self.keep_past(false);
        for (id, ranges) in hits {
            let Some((src, text)) = self.page.item(&id).and_then(|item| Some((item.src.clone(), swap(self.page.text(item)?, &ranges, &new)))) else {
                continue;
            };
            self.page.texts.insert(src, text.into());
        }
        self.after_swap();
        self.touch(cx);
        self.look_for(cx);
        self.next_found(0, cx);
    }

    pub(super) fn show_glance(&mut self) {
        let Some((id, offset)) = self.glance.take() else { return };
        let (Some(item), Some(laid)) = (self.page.item(&id), self.sheets.get(&id)) else { return };
        let caret = laid.sheet.caret(offset);
        let z = self.view.zoom;
        let spot = [item.x + caret.origin.x.as_f32() / z, item.y + caret.origin.y.as_f32() / z];
        let seen = self.seen();
        if spot[1] < seen.top + 60. / z || spot[1] > seen.bottom - 110. / z {
            self.view.at[1] = spot[1] - seen.high() * 0.35;
        }
        if spot[0] < seen.left || spot[0] > seen.right - 60. / z {
            self.view.at[0] = spot[0] - seen.wide() * 0.4;
        }
        self.hold();
    }

    pub(super) fn found_marks(&self, key: &str, c: &Colors) -> Vec<(Bounds<Pixels>, Hsla)> {
        let (Some(search), Some(laid)) = (&self.find, self.sheets.get(key)) else { return Vec::new() };
        let mut out = Vec::new();
        for (index, (_, range)) in search.found.iter().enumerate().filter(|(_, (id, _))| id == key) {
            let color: Hsla = if index == search.now { c.main.into() } else { c.marked.into() };
            let color = if index == search.now { color.opacity(0.55) } else { color };
            out.extend(laid.sheet.rects(range.clone()).into_iter().map(|area| (area, color)));
        }
        out
    }

    fn find_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let shift = event.keystroke.modifiers.shift;
        match event.keystroke.key.as_str() {
            "escape" => {
                self.close_find(cx);
                window.focus(&self.focus.clone(), cx);
            }
            "enter" if self.find.as_ref().is_some_and(|search| search.new.focus_handle(cx).is_focused(window)) => self.swap_found(false, cx),
            "enter" | "f3" => self.next_found(if shift { -1 } else { 1 }, cx),
            "down" => self.next_found(1, cx),
            "up" => self.next_found(-1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn find_bar(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let search = self.find.as_ref()?;
        let count = match search.found.len() {
            0 if search.query.read(cx).value().is_empty() => String::new(),
            0 => t("Nothing found").into(),
            many => tf("{} of {}", &[&(search.now + 1), &many]),
        };
        let field = |state: &Entity<InputState>| Input::new(state).appearance(false).bordered(false).focus_bordered(false).h(px(28.));
        let row = || div().h(px(34.)).flex().items_center().gap(px(4.));
        let first = row()
            .child(icon("search", 15., c.low))
            .child(div().flex_1().min_w_0().child(field(&search.query)))
            .child(div().flex_none().text_size(px(12.)).text_color(c.low).child(count))
            .child(
                small_icon("find-up", "up", c)
                    .tooltip(tip(t("Previous match"), t("Shift Enter")))
                    .on_click(cx.listener(|board, _, _, cx| board.next_found(-1, cx))),
            )
            .child(
                small_icon("find-down", "down", c)
                    .tooltip(tip(t("Next match"), "Enter"))
                    .on_click(cx.listener(|board, _, _, cx| board.next_found(1, cx))),
            )
            .child(small_icon("find-shut", "x", c).tooltip(tip(t("Close"), "Esc")).on_click(cx.listener(|board, _, window, cx| {
                board.close_find(cx);
                window.focus(&board.focus.clone(), cx);
            })));
        let second = search.swaps.then(|| {
            row()
                .border_t_1()
                .border_color(c.line)
                .child(icon("rename", 15., c.low))
                .child(div().flex_1().min_w_0().child(field(&search.new)))
                .child(
                    small_icon("swap-one", "check", c)
                        .tooltip(tip(t("Replace this one"), "Enter"))
                        .on_click(cx.listener(|board, _, _, cx| board.swap_found(false, cx))),
                )
                .child(
                    small_icon("swap-all", "checks", c)
                        .tooltip(tip(t("Replace all"), ""))
                        .on_click(cx.listener(|board, _, _, cx| board.swap_found(true, cx))),
                )
        });
        let bar =
            card(c).relative().occlude().child(crate::pointer::shield()).px(px(10.)).w(px(380.)).text_size(px(13.)).child(first).children(second);
        Some(div().absolute().top(px(12.)).right(px(16.)).capture_key_down(cx.listener(Self::find_key)).child(bar))
    }
}
