use super::{Account, Step, words};
use crate::theme::{Colors, MONO};
use crate::ui::widgets::{main_button, quiet_button};
use gpui::{ClipboardItem, Context, Div, FontWeight, SharedString, div, prelude::*, px};
use vibenote_lang::{t, tf};

impl Account {
    pub(super) fn rescue_page(&self, key: SharedString, saved: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (copied, kept) = (key.clone(), key.clone());
        let copy = quiet_button("key-copy", t("Copy"), c).on_click(cx.listener(move |account, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string()));
            account.kept(t("Copied"), cx);
        }));
        let save = quiet_button("key-save", t("Save as a file"), c).on_click(cx.listener(move |_, _, _, cx| Self::store(kept.clone(), cx)));
        let done = main_button("key-done", t("I have kept the key"), c)
            .when(!saved, |button| button.opacity(0.5))
            .when(saved, |button| button.on_click(cx.listener(|account, _, _, cx| account.next(cx))));
        div()
            .max_w(px(520.))
            .pt(px(6.))
            .child(div().pb(px(6.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(t("Your rescue key")))
            .child(words(
                t("If you forget your password, only this key brings your notes back. Nobody else can, not even the admin of the server. It is shown only once."),
                c,
            ))
            .child(
                div()
                    .my(px(14.))
                    .p(px(14.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(c.line)
                    .bg(c.bg)
                    .font_family(MONO)
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .child(key),
            )
            .child(div().flex().items_center().gap(px(9.)).child(copy).child(save).children(self.note.clone().map(|note| words(note, c))))
            .children(self.problem(c))
            .child(div().pt(px(18.)).flex().child(done))
    }

    fn kept(&mut self, note: impl Into<SharedString>, cx: &mut Context<Self>) {
        if let Step::Key { saved, .. } = &mut self.step {
            *saved = true;
        }
        self.note = Some(note.into());
        cx.notify();
    }

    fn store(key: SharedString, cx: &mut Context<Self>) {
        let home = dirs::document_dir().unwrap_or_default();
        #[cfg(feature = "drive")]
        let home = std::env::var_os("VIBENOTE_HOME").map_or(home, Into::into);
        #[cfg(feature = "drive")]
        let asked = std::future::ready(Ok::<_, ()>(Ok::<_, ()>(Some(home.join("key.txt")))));
        #[cfg(not(feature = "drive"))]
        let asked = cx.prompt_for_new_path(&home, Some(t("VibeSync rescue key.txt")));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = asked.await else { return };
            let done = std::fs::write(&path, format!("VibeSync\r\n{key}\r\n"));
            let _ = this.update(cx, |account, cx| match done {
                Ok(()) => account.kept(t("Saved"), cx),
                Err(error) => {
                    account.fault = Some(tf("Saving failed: {}", &[&error]));
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
