use super::field::{Name, frame};
use super::home::size;
use super::{Account, words};
use crate::book::book;
use crate::cloud::{Health, cloud};
use crate::theme::Colors;
use crate::ui::Ask;
use crate::ui::widgets::{choice, choices, heading, icon, quiet_button, small_icon, tip};
use gpui::{Context, Div, FontWeight, PathPromptOptions, SharedString, div, prelude::*, px};
use gpui_component::input::Input;
use std::path::PathBuf;
use vibenote_core::vault::Vault;
use vibenote_lang::{many, t, tf};
use vibesync::{Place, Role};

fn row(sign: &'static str, name: String, note: String, c: &Colors) -> Div {
    let text = div()
        .flex_1()
        .min_w_0()
        .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name))
        .when(!note.is_empty(), |text| text.child(words(note, c).text_size(px(12.5)).line_height(px(17.)).text_color(c.low)));
    div().py(px(9.)).flex().items_center().gap(px(12.)).border_b_1().border_color(c.line).child(icon(sign, 16., c.accent)).child(text)
}

fn title(text: &str, c: &Colors) -> Div {
    div().pt(px(20.)).pb(px(2.)).child(heading(text.to_string(), c))
}

impl Account {
    pub(super) fn books(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let shelf = cloud(cx);
        let places = shelf.read(cx).notebooks();
        let (open, asked): (Vec<Place>, Vec<Place>) = places.into_iter().partition(|place| place.accepted);
        let away: Vec<Place> = open.iter().filter(|place| shelf.read(cx).copies(&place.id, cx).is_empty()).cloned().collect();
        let asked: Vec<_> = asked.iter().map(|place| self.invitation(place, c, cx)).collect();
        let away: Vec<_> = away.iter().map(|place| self.away(place, c, cx)).collect();
        let local = self.local(c, cx);
        div()
            .when(!asked.is_empty(), |page| page.child(title(t("Invitations"), c)).children(asked))
            .when(!local.is_empty(), |page| page.child(title(t("On this computer"), c)).children(local))
            .when(!away.is_empty(), |page| page.child(title(t("From other devices and people"), c)).children(away))
            .child(title(t("Join with a link"), c))
            .child(self.joining(c, cx))
    }

    fn local(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<Div> {
        let shelf = cloud(cx);
        let saved = &book(cx).read(cx).saved;
        let mut roots: Vec<PathBuf> = saved.books.iter().chain(saved.shares.keys()).filter(|root| root.is_dir()).cloned().collect();
        let mut seen = std::collections::HashSet::new();
        roots.retain(|root| seen.insert(root.clone()));
        let here = book(cx).read(cx).vault.as_ref().map(|vault| vault.root.clone());
        let mut rows = Vec::new();
        for (index, root) in roots.into_iter().enumerate() {
            let health = shelf.read(cx).health(&root, cx);
            let place = shelf.read(cx).share_at(&root, cx).and_then(|share| shelf.read(cx).place(&share.space));
            let on = health != Health::Off;
            let mut note = if on { health.text() } else { root.display().to_string() };
            if let Some(place) = place.as_ref().filter(|place| on && place.members > 1) {
                note.push_str(", ");
                note.push_str(&many(place.members as usize, "1 person", "{} people"));
            }
            let switch = [(t("On"), true), (t("Off"), false)].map(|(label, value)| {
                let root = root.clone();
                choice(label, on == value, c).h(px(26.)).on_click(cx.listener(move |account, _, _, cx| account.switch(root.clone(), value, cx)))
            });
            let share = place.filter(|_| on && here.as_ref() == Some(&root)).map(|_| {
                small_icon("people", "people", c)
                    .tooltip(tip(t("Share this notebook"), ""))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Run("book.share"))))
            });
            let sign = if on { health.sign() } else { "book" };
            let name = Vault { root: root.clone() }.name();
            rows.push(row(sign, name, note, c).children(share).child(choices(c).id(("sync", index)).children(switch)));
            for (path, why) in self.lost(&root, cx) {
                rows.push(words(tf("“{}” is not synced: {}", &[&path, &why]), c).pl(px(28.)).pt(px(4.)).text_size(px(12.)));
            }
        }
        rows
    }

    fn lost(&self, root: &std::path::Path, cx: &Context<Self>) -> Vec<(String, String)> {
        let shelf = cloud(cx).read(cx);
        shelf.share_at(root, cx).filter(|share| share.on).map(|share| shelf.skipped(&share.space)).unwrap_or_default().into_iter().take(5).collect()
    }

    fn switch(&mut self, root: PathBuf, on: bool, cx: &mut Context<Self>) {
        if cloud(cx).read(cx).share_at(&root, cx).is_some_and(|share| share.on) == on {
            return;
        }
        if on {
            self.run(cx, |cloud, cx| cloud.turn_on(root, cx), |_, (), _| {});
        } else {
            cloud(cx).update(cx, |cloud, cx| cloud.turn_off(&root, cx));
        }
    }

    fn invitation(&self, place: &Place, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (take, leave) = (place.id.clone(), place.id.clone());
        let yes =
            quiet_button(SharedString::from(format!("yes-{take}")), t("Accept"), c).h(px(30.)).on_click(cx.listener(move |account, _, _, cx| {
                let space = take.clone();
                account.run(cx, |cloud, cx| cloud.ask(cx, |sync| async move { sync.accept_space(&space).await }), |_, (), _| {});
            }));
        let no =
            quiet_button(SharedString::from(format!("no-{leave}")), t("Decline"), c).h(px(30.)).on_click(cx.listener(move |account, _, _, cx| {
                let space = leave.clone();
                account.run(cx, |cloud, cx| cloud.ask(cx, |sync| async move { sync.leave_space(&space).await }), |_, (), _| {});
            }));
        let note = if place.role == Role::Viewer { tf("From {}, read only", &[&place.owner]) } else { tf("From {}", &[&place.owner]) };
        row("people", place.name.clone(), note, c).child(yes).child(no)
    }

    fn away(&self, place: &Place, c: &Colors, cx: &mut Context<Self>) -> Div {
        let mut note = size(place.size);
        if place.role != Role::Owner {
            note = tf("From {}", &[&place.owner]) + ", " + &note;
        }
        let space = place.id.clone();
        let load = quiet_button(SharedString::from(format!("load-{space}")), t("Load here"), c)
            .h(px(30.))
            .on_click(cx.listener(move |account, _, _, cx| account.load(space.clone(), cx)));
        row("cloud-load", place.name.clone(), note, c).child(load)
    }

    fn load(&mut self, space: String, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t("Put it here").into()) };
        let asked = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let Some(home) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |account, cx| account.bring(&space, &home, cx));
        })
        .detach();
    }

    pub fn bring(&mut self, space: &str, home: &std::path::Path, cx: &mut Context<Self>) {
        match cloud(cx).update(cx, |cloud, cx| cloud.load(space, home, cx)) {
            Ok(root) => book(cx).update(cx, |book, cx| book.open(&root, cx)),
            Err(text) => self.fault = Some(text),
        }
        cx.notify();
    }

    fn joining(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let input = Input::new(self.fields.input(Name::Link)).appearance(false).bordered(false).focus_bordered(false);
        let go = quiet_button("join", t("Join"), c).on_click(cx.listener(|account, _, _, cx| account.join(cx)));
        div().pt(px(6.)).flex().gap(px(9.)).child(frame(c).flex_1().child(input)).child(go)
    }

    pub(super) fn join(&mut self, cx: &mut Context<Self>) {
        let link = self.fields.text(Name::Link, cx);
        if !link.is_empty() {
            self.run(cx, |cloud, cx| cloud.ask(cx, |sync| async move { sync.join(&link).await }), |account, space, cx| account.load(space, cx));
        }
    }
}
