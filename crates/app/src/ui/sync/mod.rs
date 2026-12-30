mod books;
mod chip;
mod entry;
mod field;
mod home;
mod people;
mod seats;
mod sign;

use crate::cloud::{Cloud, cloud};
use crate::theme::{Colors, colors};
use field::{Fields, Name};
use gpui::{Context, Div, EventEmitter, SharedString, Subscription, Task, Window, div, prelude::*, px};
use gpui_component::input::InputEvent;
use std::time::Duration;
use vibenote_lang::t;
use vibesync::{About, AccountState};

pub use people::People;

use super::Ask;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    In,
    Up,
    Lost,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Form,
    Mail,
    Waiting,
    Key { key: SharedString, saved: bool },
}

impl Step {
    fn at(state: AccountState) -> Self {
        match state {
            AccountState::Confirm => Self::Mail,
            AccountState::Waiting => Self::Waiting,
            AccountState::Active | AccountState::Blocked => Self::Form,
        }
    }
}

pub struct Account {
    way: Way,
    step: Step,
    after: AccountState,
    fields: Fields,
    about: Option<Result<About, String>>,
    busy: bool,
    fault: Option<String>,
    note: Option<SharedString>,
    looking: Option<Task<()>>,
    work: Option<Task<()>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Ask> for Account {}

impl Account {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fields = Fields::new(window, cx);
        let mut watch = vec![cx.observe(&cloud(cx), |_, _, cx| cx.notify()), cx.observe(&crate::book::book(cx), |_, _, cx| cx.notify())];
        for (name, input) in fields.all() {
            watch.push(cx.subscribe(input, move |account, _, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    account.fault = None;
                    if name == Name::Server {
                        account.look(cx);
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => account.go(cx),
                _ => {}
            }));
        }
        let mut account = Self {
            way: Way::In,
            step: Step::Form,
            after: AccountState::Active,
            fields,
            about: None,
            busy: false,
            fault: None,
            note: None,
            looking: None,
            work: None,
            _watch: watch,
        };
        if cloud(cx).read(cx).sync.as_ref().is_some_and(|sync| sync.me().is_none()) {
            account.look(cx);
        }
        account
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        self.about = None;
        let server = self.fields.server(cx);
        self.looking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let Ok(asked) = this.update(cx, |_, cx| cloud(cx).update(cx, |cloud, cx| cloud.ask(cx, |sync| async move { sync.about(&server).await })))
            else {
                return;
            };
            let about = asked.await;
            let _ = this.update(cx, |account, cx| {
                account.about = Some(about);
                cx.notify();
            });
        }));
    }

    fn run<T: 'static>(
        &mut self,
        cx: &mut Context<Self>,
        start: impl FnOnce(&mut Cloud, &mut Context<Cloud>) -> Task<Result<T, String>>,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        if self.busy {
            return;
        }
        (self.busy, self.fault) = (true, None);
        let work = cloud(cx).update(cx, start);
        self.work = Some(cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |account, cx| {
                account.busy = false;
                match done {
                    Ok(done) => then(account, done, cx),
                    Err(text) => account.fault = Some(text),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn problem(&self, c: &Colors) -> Option<Div> {
        let text = self.fault.clone()?;
        Some(div().pt(px(10.)).text_size(px(13.)).line_height(px(19.)).text_color(c.danger).child(text))
    }
}

fn words(text: impl Into<SharedString>, c: &Colors) -> Div {
    div().text_size(px(13.)).line_height(px(20.)).text_color(c.mid).child(text.into())
}

impl Render for Account {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let shelf = cloud(cx);
        let now = shelf.read(cx);
        if let Some(broken) = &now.broken {
            return div().pt(px(6.)).child(words(broken.clone(), &c));
        }
        let me = now.sync.as_ref().and_then(|sync| sync.me());
        match (&self.step, me) {
            (Step::Key { key, saved }, _) => self.rescue_page(key.clone(), *saved, &c, cx),
            (_, Some(me)) => self.home(&me, &c, cx),
            (Step::Form, None) => self.form(&c, cx),
            (Step::Mail, None) => self.mail_page(&c, cx),
            (Step::Waiting, None) => div()
                .pt(px(6.))
                .child(words(t("Your account is waiting for the admin of the server to agree. You can sign in afterwards."), &c))
                .child(self.back(&c, cx)),
        }
    }
}
