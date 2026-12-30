use super::field::frame;
use super::people::{DAYS, MANY, People};
use super::words;
use crate::cloud::cloud;
use crate::theme::Colors;
use crate::ui::widgets::{choice, choices, heading, icon, quiet_button, small_icon, tip};
use gpui::{ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use vibenote_lang::{many, t, tf};
use vibesync::{Member, Role, Shared, fingerprint};

fn role_label(role: Role) -> &'static str {
    match role {
        Role::Owner => t("Owner"),
        Role::Editor => t("Can edit"),
        Role::Viewer => t("Can only read"),
    }
}

fn row(sign: &'static str, name: impl Into<SharedString>, note: String, c: &Colors) -> Div {
    let text = div()
        .flex_1()
        .min_w_0()
        .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name.into()))
        .child(words(note, c).truncate().text_size(px(12.5)).line_height(px(17.)).text_color(c.low));
    div().py(px(8.)).flex().items_center().gap(px(12.)).border_b_1().border_color(c.line).child(icon(sign, 16., c.accent)).child(text)
}

impl People {
    pub(super) fn rows(&self, is_owner: bool, c: &Colors, cx: &mut Context<Self>) -> Vec<Div> {
        let me = cloud(cx).read(cx).sync.as_ref().and_then(|sync| sync.me()).map(|me| me.id);
        self.members.iter().map(|member| self.row_of(member, is_owner, me == Some(member.id), c, cx)).collect()
    }

    fn row_of(&self, member: &Member, is_owner: bool, is_me: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let user = member.id;
        let name = if is_me { tf("{} (you)", &[&member.name]) } else { member.name.clone() };
        let note = if member.accepted { member.email.clone() } else { tf("{}, has not accepted yet", &[&member.email]) };
        let mark = tf("Key fingerprint: {}", &[&fingerprint(&member.public)]);
        let line = row("person", name, note, c);
        let key = small_icon(("key", user as usize), "key", c).tooltip(tip(mark, ""));
        if !is_owner || is_me || member.role == Role::Owner {
            return line.child(key).child(words(role_label(member.role), c));
        }
        let roles = [(t("Can edit"), Role::Editor), (t("Can only read"), Role::Viewer)].map(|(label, role)| {
            let on = member.role == role;
            choice(label, on, c)
                .h(px(26.))
                .text_size(px(12.))
                .when(!on, |choice| choice.on_click(cx.listener(move |people, _, _, cx| people.set(user, role, cx))))
        });
        line.child(key).child(choices(c).id(("roles", user as usize)).children(roles)).child(self.out(user, c, cx))
    }

    fn out(&self, user: i64, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let click = cx.listener(move |people: &mut Self, _: &gpui::ClickEvent, _, cx| people.remove(user, cx));
        if self.sure == Some(user) {
            return quiet_button(("sure", user as usize), t("Remove?"), c).h(px(28.)).px(px(10.)).text_color(c.danger).on_click(click);
        }
        small_icon(("out", user as usize), "x", c).tooltip(tip(t("Remove from the notebook"), "")).on_click(click)
    }

    fn set(&mut self, user: i64, role: Role, cx: &mut Context<Self>) {
        let Some(space) = self.space.clone() else { return };
        self.run(
            cx,
            |cloud, cx| cloud.ask(cx, move |sync| async move { sync.set_role(&space, user, role).await }),
            |people, (), cx| people.reload(cx),
        );
    }

    fn remove(&mut self, user: i64, cx: &mut Context<Self>) {
        if self.sure.replace(user) != Some(user) {
            return cx.notify();
        }
        self.sure = None;
        let Some(space) = self.space.clone() else { return };
        self.run(
            cx,
            |cloud, cx| cloud.ask(cx, move |sync| async move { sync.remove_member(&space, user).await }),
            |people, (), cx| people.reload(cx),
        );
    }

    pub(super) fn leave(&mut self, cx: &mut Context<Self>) {
        if self.sure.replace(0) != Some(0) {
            return cx.notify();
        }
        let Some(space) = self.space.clone() else { return };
        let own = space.clone();
        self.run(
            cx,
            |cloud, cx| cloud.ask(cx, |sync| async move { sync.leave_space(&space).await }),
            move |_, (), cx| {
                crate::cloud::cloud(cx).update(cx, |cloud, cx| cloud.forget(&own, cx));
                cx.emit(crate::ui::Ask::Say(t("You left the notebook. Your copy stays here and is no longer synced.").into(), false));
            },
        );
    }

    pub(super) fn linking(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let days = DAYS.map(|days| {
            choice(many(days as usize, "1 day", "{} days"), self.days == days, c).on_click(cx.listener(move |people, _, _, cx| {
                people.days = days;
                cx.notify();
            }))
        });
        let make = quiet_button("link-make", t("Create and copy a link"), c).on_click(cx.listener(|people, _, _, cx| people.link(cx)));
        let shown = self.fresh.clone().map(|link| {
            let copied = link.clone();
            let copy = small_icon("link-copy", "copy", c)
                .tooltip(tip(t("Copy"), ""))
                .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string())));
            div().pt(px(9.)).child(frame(c).pl(px(11.)).child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).child(link)).child(copy))
        });
        div()
            .child(div().pt(px(20.)).pb(px(8.)).child(heading(t("With a link"), c)))
            .child(words(t("Whoever has the link can join, with the right chosen above. Only pass it on to people you know."), c))
            .child(div().pt(px(10.)).flex().items_center().gap(px(9.)).child(choices(c).id("days").children(days)).child(make))
            .children(shown)
            .children(self.links.iter().enumerate().map(|(index, link)| self.link_row(index, link, c, cx)))
    }

    fn link_row(&self, index: usize, link: &Shared, c: &Colors, cx: &mut Context<Self>) -> Div {
        let note = tf("Until {}", &[&vibenote_core::day_of(link.ends)]);
        let id = link.id.clone();
        let cut = small_icon(("cut", index), "x", c).tooltip(tip(t("Switch the link off"), "")).on_click(cx.listener(move |people, _, _, cx| {
            let (Some(space), id) = (people.space.clone(), id.clone()) else { return };
            people.fresh = None;
            people.run(cx, |cloud, cx| cloud.ask(cx, |sync| async move { sync.cut_link(&space, &id).await }), |people, (), cx| people.reload(cx));
        }));
        row("link", role_label(link.role), note, c).child(cut)
    }

    fn link(&mut self, cx: &mut Context<Self>) {
        let (Some(space), role, days) = (self.space.clone(), self.role, self.days) else { return };
        let start = |cloud: &mut crate::cloud::Cloud, cx: &mut Context<crate::cloud::Cloud>| {
            cloud.ask(cx, move |sync| async move { sync.share_link(&space, role, MANY, days).await })
        };
        self.run(cx, start, |people, link, cx| {
            if std::env::var_os("VIBENOTE_DRIVE").is_none() {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
            }
            people.fresh = Some(link.into());
            people.reload(cx);
        });
    }
}
