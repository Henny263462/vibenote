use crate::book::book;
use crate::cloud::{Health, cloud};
use crate::theme::Colors;
use crate::ui::Ask;
use crate::ui::side::Side;
use crate::ui::widgets::{tip, tool_button};
use gpui::{Context, Div, Stateful, prelude::*};

impl Side {
    pub(in crate::ui) fn sync_sign(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let root = book(cx).read(cx).vault.as_ref()?.root.clone();
        let health = cloud(cx).read(cx).health(&root, cx);
        if health == Health::Off {
            return None;
        }
        let bad = matches!(health, Health::Bad(_));
        let button = tool_button("sync-sign", health.sign(), bad, c).tooltip(tip(health.text(), ""));
        Some(button.on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("app.sync")))))
    }
}
