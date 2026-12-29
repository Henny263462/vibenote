use super::settings::Settings;
use super::widgets::{icon, small_icon, tip};
use crate::book::book;
use crate::commands::{COMMANDS, Command, keys_of, match_keys, pressed, spell};
use crate::theme::Colors;
use gpui::{Context, Div, KeyDownEvent, SharedString, Stateful, Window, div, prelude::*, px};
use vibenote_lang::{t, tf};

impl Settings {
    pub(super) fn keys(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let own = book(cx).read(cx).saved.keys.clone();
        let rows: Vec<Stateful<Div>> = COMMANDS.iter().map(|command| self.key_row(command, &own, c, cx)).collect();
        div()
            .child(
                div()
                    .pb(px(8.))
                    .text_size(px(12.5))
                    .text_color(c.low)
                    .child(t("Click a shortcut and press the new keys. Del removes it, Esc cancels.")),
            )
            .children(rows)
    }

    fn key_row(
        &self,
        command: &'static Command,
        own: &std::collections::BTreeMap<String, String>,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, keys) = (command.id, keys_of(command, own));
        let waits = self.catch == Some(id);
        let clash = self.clash.as_ref().filter(|(other, _)| *other == id).map(|(_, text)| text.clone());
        let label = match () {
            _ if waits => t("Press keys …").to_string(),
            _ if keys.is_empty() => t("none").into(),
            _ => spell(&keys),
        };
        let hover = c.track;
        div()
            .id(id)
            .h(px(36.))
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(px(13.))
            .child(icon(command.icon, 15., c.low))
            .child(div().flex_1().min_w_0().truncate().child(command.name()))
            .children(clash.map(|text| div().text_size(px(12.)).text_color(c.danger).child(text)))
            .when(own.contains_key(id), |row| {
                row.child(
                    small_icon(SharedString::from(format!("{id}-back")), "restore", c)
                        .size(px(24.))
                        .tooltip(tip(t("Restore defaults"), ""))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            book(cx).update(cx, |book, cx| book.set(cx, |saved| drop(saved.keys.remove(id))));
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .id(SharedString::from(format!("{id}-keys")))
                    .h(px(26.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(7.))
                    .bg(if waits { c.soft } else { c.hover })
                    .text_size(px(12.))
                    .text_color(if waits {
                        c.accent
                    } else if keys.is_empty() {
                        c.low
                    } else {
                        c.text
                    })
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(label)
                    .on_click(cx.listener(move |settings, _, window, cx| {
                        let focus = settings.focus.clone();
                        window.focus(&focus, cx);
                        (settings.catch, settings.clash) = (Some(id), None);
                        cx.notify();
                    })),
            )
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.catch else { return };
        cx.stop_propagation();
        let stroke = &event.keystroke;
        let held = stroke.modifiers;
        let new = match stroke.key.as_str() {
            "control" | "shift" | "alt" | "platform" | "function" => return,
            "escape" => {
                self.catch = None;
                return cx.notify();
            }
            "delete" | "backspace" if !held.modified() => String::new(),
            key if !held.control && !held.alt && !(key.len() > 1 && key.starts_with('f')) => return,
            _ => pressed(stroke),
        };
        self.catch = None;
        let taken = match_keys(stroke, &book(cx).read(cx).saved.keys).filter(|other| *other != id && !new.is_empty());
        self.clash = taken.and_then(crate::commands::find).map(|other| (id, tf("already used by: {}", &[&other.name()])));
        if self.clash.is_none() {
            book(cx).update(cx, |book, cx| book.set(cx, |saved| drop(saved.keys.insert(id.into(), new))));
        }
        cx.notify();
    }
}
