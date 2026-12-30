use super::field::Name;
use super::{Account, Step, Way, words};
use crate::cloud::cloud;
use crate::theme::Colors;
use crate::ui::widgets::{choice, choices, link, main_button};
use gpui::{Context, Div, SharedString, div, prelude::*, px};
use vibenote_lang::{t, tf};
use vibesync::{AccountState, Entry, Error, Fault, SignUp};

const SHORTEST: usize = 10;
const SOURCE: &str = "https://github.com/Henny263462/vibesync";

impl Account {
    fn turn(&mut self, way: Way, cx: &mut Context<Self>) {
        (self.way, self.fault, self.note) = (way, None, None);
        cx.notify();
    }

    fn entry(&self) -> Option<Entry> {
        self.about.as_ref()?.as_ref().ok().map(|about| if about.setup { Entry::Invite } else { about.entry })
    }

    pub(super) fn form(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let ways = [(t("Sign in"), Way::In), (t("Create an account"), Way::Up)].map(|(label, way)| {
            let on = self.way == way || self.way == Way::Lost && way == Way::In;
            choice(label, on, c).on_click(cx.listener(move |account, _, _, cx| account.turn(way, cx)))
        });
        let names: &[Name] = match (self.way, self.entry()) {
            (Way::In, _) => &[Name::Email, Name::Password],
            (Way::Lost, _) => &[Name::Email, Name::Key, Name::Password, Name::Again],
            (Way::Up, Some(Entry::Closed)) => &[],
            (Way::Up, Some(Entry::Invite)) => &[Name::Person, Name::Email, Name::Password, Name::Again, Name::Code],
            (Way::Up, _) => &[Name::Person, Name::Email, Name::Password, Name::Again],
        };
        let lead = match (self.way, self.entry()) {
            (Way::In, _) => t("With an account your notebooks are the same on all your devices, and you can share them with others."),
            (Way::Lost, _) => t("With the rescue key you set a new password. Your notes stay."),
            (Way::Up, Some(Entry::Invite)) => t("This server needs an invitation code for new accounts."),
            (Way::Up, Some(Entry::Request)) => t("The admin of this server has to agree to new accounts."),
            (Way::Up, Some(Entry::Closed)) => t("This server takes no new accounts. Choose another one or run your own."),
            (Way::Up, _) => t("Everything is encrypted on this computer before it is sent. The server cannot read your notes."),
        };
        let label = match (self.busy, self.way) {
            (true, _) => t("One moment …"),
            (_, Way::In) => t("Sign in"),
            (_, Way::Up) => t("Create an account"),
            (_, Way::Lost) => t("Set new password"),
        };
        let lost = self.way == Way::In;
        let button = main_button("sign", label, c)
            .mt(px(18.))
            .when(self.busy, |button| button.opacity(0.6))
            .on_click(cx.listener(|account, _, _, cx| account.go(cx)));
        div()
            .max_w(px(440.))
            .pt(px(8.))
            .child(div().flex().child(choices(c).children(ways)))
            .child(words(lead, c).pt(px(14.)))
            .children(names.iter().map(|name| self.fields.row(*name, c)))
            .child(self.fields.row(Name::Server, c))
            .child(self.known(c))
            .children(self.problem(c))
            .when(!names.is_empty(), |page| page.child(button))
            .when(lost, |page| {
                let lost = link("lost", t("Forgot your password?"), c).on_click(cx.listener(|account, _, _, cx| account.turn(Way::Lost, cx)));
                page.child(div().pt(px(12.)).flex().child(lost))
            })
    }

    fn known(&self, c: &Colors) -> Div {
        let small = |text: SharedString| div().pt(px(5.)).text_size(px(12.)).line_height(px(17.)).text_color(c.low).child(text);
        match &self.about {
            None => small(t("Looking for the server …").into()),
            Some(Err(text)) => small(text.clone().into()).text_color(c.danger),
            Some(Ok(about)) => small(format!("{}, {}.", about.name, about.version).into())
                .flex()
                .gap(px(6.))
                .child(link("host", t("Run your own server"), c).text_size(px(12.)).on_click(|_, _, cx| cx.open_url(SOURCE))),
        }
    }

    fn password(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let (first, again) = (self.fields.text(Name::Password, cx), self.fields.text(Name::Again, cx));
        if first.chars().count() < SHORTEST {
            self.fault = Some(tf("The password needs at least {} characters.", &[&SHORTEST]));
        } else if first != again {
            self.fault = Some(t("The two passwords are not the same.").into());
        }
        cx.notify();
        self.fault.is_none().then_some(first)
    }

    pub(super) fn go(&mut self, cx: &mut Context<Self>) {
        let is_in = cloud(cx).read(cx).sync.as_ref().is_some_and(|sync| sync.me().is_some());
        if self.busy || is_in && !matches!(self.step, Step::Key { .. }) {
            if is_in {
                self.join(cx);
            }
            return;
        }
        self.fault = None;
        let (server, email) = (self.fields.server(cx), self.fields.text(Name::Email, cx));
        match (&self.step, self.way) {
            (Step::Key { .. } | Step::Waiting, _) => {}
            (Step::Mail, _) => self.confirm(cx),
            (Step::Form, Way::In) => self.sign_in(cx),
            (Step::Form, Way::Lost) => {
                let Some(password) = self.password(cx) else { return };
                let key = self.fields.text(Name::Key, cx);
                let work = move |cloud: &mut crate::cloud::Cloud, cx: &mut Context<crate::cloud::Cloud>| {
                    cloud.ask(cx, |sync| async move { sync.rescue(&server, &email, &key, &password).await })
                };
                self.run(cx, work, |account, key, _| account.step = Step::Key { key: key.into(), saved: false });
            }
            (Step::Form, Way::Up) => {
                let Some(password) = self.password(cx) else { return };
                let name = self.fields.text(Name::Person, cx);
                let new = SignUp { server, email, name, password, lang: vibenote_lang::code().into(), code: self.fields.text(Name::Code, cx) };
                self.run(
                    cx,
                    |cloud, cx| cloud.ask(cx, |sync| async move { sync.sign_up(new).await }),
                    |account, joined, _| {
                        account.after = joined.state;
                        account.step = Step::Key { key: joined.rescue.into(), saved: false };
                    },
                );
            }
        }
    }

    fn sign_in(&mut self, cx: &mut Context<Self>) {
        let (server, email, password) = (self.fields.server(cx), self.fields.text(Name::Email, cx), self.fields.text(Name::Password, cx));
        self.run(
            cx,
            |cloud, cx| {
                cloud.ask(cx, |sync| async move {
                    match sync.sign_in(&server, &email, &password).await {
                        Err(Error::Refused(Fault::State, Some(text))) if text == "confirm" => Ok(AccountState::Confirm),
                        Err(Error::Refused(Fault::State, Some(text))) if text == "waiting" => Ok(AccountState::Waiting),
                        done => done.map(|_| AccountState::Active),
                    }
                })
            },
            |account, state, _| (account.way, account.step) = (Way::In, Step::at(state)),
        );
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let text = |name| self.fields.text(name, cx);
        let (server, email, password, code) = (self.fields.server(cx), text(Name::Email), text(Name::Password), text(Name::Code));
        self.run(
            cx,
            |cloud, cx| cloud.ask(cx, |sync| async move { sync.confirm(&server, &email, &password, &code).await }),
            |account, state, cx| {
                account.after = state;
                account.next(cx);
            },
        );
    }

    pub(super) fn next(&mut self, cx: &mut Context<Self>) {
        self.step = Step::at(self.after);
        self.busy = false;
        if self.after == AccountState::Active {
            self.sign_in(cx);
        }
        cx.notify();
    }

    pub(super) fn back(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        div().pt(px(14.)).flex().child(link("back", t("Back to sign in"), c).on_click(cx.listener(|account, _, _, cx| {
            account.step = Step::Form;
            account.turn(Way::In, cx);
        })))
    }

    pub(super) fn mail_page(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let button = main_button("confirm", if self.busy { t("One moment …") } else { t("Confirm") }, c);
        div()
            .max_w(px(440.))
            .pt(px(6.))
            .child(words(tf("The server sent a code to {}. Type it in here.", &[&self.fields.text(Name::Email, cx)]), c))
            .child(self.fields.row(Name::Code, c))
            .children(self.problem(c))
            .child(button.mt(px(18.)).on_click(cx.listener(|account, _, _, cx| account.go(cx))))
            .child(self.back(c, cx))
    }
}
