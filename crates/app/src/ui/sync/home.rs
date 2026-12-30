use super::{Account, Step, words};
use crate::cloud::cloud;
use crate::theme::Colors;
use crate::ui::widgets::{icon, link, quiet_button};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, relative};
use vibenote_lang::{t, tf};
use vibesync::{Me, State};

pub(super) fn size(bytes: u64) -> String {
    let (value, unit) = match bytes {
        0..1_000_000 => (bytes as f64 / 1e3, "KB"),
        1_000_000..1_000_000_000 => (bytes as f64 / 1e6, "MB"),
        _ => (bytes as f64 / 1e9, "GB"),
    };
    let text = format!("{value:.*} {unit}", usize::from(value < 10. && unit != "KB"));
    if vibenote_lang::code() == "de" { text.replace('.', ",") } else { text }
}

impl Account {
    pub(super) fn home(&self, me: &Me, c: &Colors, cx: &mut Context<Self>) -> Div {
        let shelf = cloud(cx);
        let (state, server) = (shelf.read(cx).state(), shelf.read(cx).sync.as_ref().and_then(|sync| sync.server()).unwrap_or_default());
        let place = server.split("://").last().unwrap_or_default().to_string();
        let (sign, told) = match state {
            State::SignedOut | State::Offline => ("cloud-off", tf("{} cannot be reached. Changes are sent later.", &[&place])),
            State::Working => ("sync", tf("Syncing with {} …", &[&place])),
            State::Live => ("cloud", tf("Connected to {}", &[&place])),
        };
        let out = quiet_button("sign-out", t("Sign out"), c).h(px(32.)).on_click(cx.listener(|account, _, _, cx| {
            account.step = Step::Form;
            account.run(cx, |cloud, cx| cloud.ask(cx, |sync| async move { sync.sign_out().await }), |account, (), cx| account.look(cx));
        }));
        let share = (me.used as f32 / me.limit.max(1) as f32).clamp(0., 1.);
        let bar = div().h(px(5.)).w_full().rounded(px(3.)).bg(c.track).child(div().h_full().w(relative(share)).rounded(px(3.)).bg(c.main));
        let web = link("web", t("Devices, password and account on the web"), c).on_click(move |_, _, cx| cx.open_url(&server));
        div()
            .child(
                div()
                    .py(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(icon("person", 22., c.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(me.name.clone()))
                            .child(words(me.email.clone(), c).text_color(c.low)),
                    )
                    .child(out),
            )
            .child(div().pb(px(10.)).flex().items_center().gap(px(8.)).child(icon(sign, 15., c.mid)).child(words(told, c)))
            .child(bar)
            .child(
                div()
                    .pt(px(6.))
                    .pb(px(14.))
                    .flex()
                    .justify_between()
                    .child(words(tf("{} of {} used", &[&size(me.used), &size(me.limit)]), c).text_size(px(12.)))
                    .child(web.text_size(px(12.))),
            )
            .children(self.problem(c))
            .child(self.books(c, cx))
    }
}
