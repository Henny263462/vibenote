use super::field::frame;
use super::words;
use crate::book::book;
use crate::cloud::{Cloud, Heard, cloud};
use crate::theme::{Colors, colors};
use crate::ui::Ask;
use crate::ui::widgets::{card, choice, choices, heading, main_button, quiet_button, small_icon};
use gpui::{Context, Div, Entity, EventEmitter, FontWeight, SharedString, Subscription, Task, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use vibenote_lang::{t, tf};
use vibesync::{Event, Member, Place, Role, Shared};

pub(super) const DAYS: [u32; 3] = [1, 7, 30];
pub(super) const MANY: u32 = 100;

pub struct People {
    pub(super) space: Option<String>,
    pub(super) members: Vec<Member>,
    pub(super) links: Vec<Shared>,
    pub(super) email: Entity<InputState>,
    pub(super) role: Role,
    pub(super) days: u32,
    pub(super) fresh: Option<SharedString>,
    pub(super) sure: Option<i64>,
    note: Option<SharedString>,
    fault: Option<String>,
    pub(super) busy: bool,
    work: Option<Task<()>>,
    _watch: [Subscription; 3],
}

impl EventEmitter<Ask> for People {}

impl People {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| InputState::new(window, cx).placeholder(t("E-mail address")));
        let watch = [
            cx.observe(&cloud(cx), |people, shelf, cx| {
                let space = shelf.read(cx).here(cx);
                if people.space != space {
                    people.space = space;
                    people.reload(cx);
                }
                cx.notify();
            }),
            cx.subscribe(&cloud(cx), |people, _, heard: &Heard, cx| {
                if heard.0 == Event::Spaces && !people.busy {
                    people.reload(cx);
                }
            }),
            cx.subscribe(&email, |people, _, event: &InputEvent, cx| match event {
                InputEvent::PressEnter { .. } => people.invite(cx),
                _ => cx.notify(),
            }),
        ];
        let mut people = Self {
            space: cloud(cx).read(cx).here(cx),
            members: Vec::new(),
            links: Vec::new(),
            email,
            role: Role::Editor,
            days: 7,
            fresh: None,
            sure: None,
            note: None,
            fault: None,
            busy: false,
            work: None,
            _watch: watch,
        };
        people.reload(cx);
        people
    }

    pub(super) fn place(&self, cx: &Context<Self>) -> Option<Place> {
        cloud(cx).read(cx).place(self.space.as_deref()?)
    }

    pub(super) fn run<T: 'static>(
        &mut self,
        cx: &mut Context<Self>,
        start: impl FnOnce(&mut Cloud, &mut Context<Cloud>) -> Task<Result<T, String>>,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        if self.busy {
            return;
        }
        (self.busy, self.fault, self.note) = (true, None, None);
        let work = cloud(cx).update(cx, start);
        self.work = Some(cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |people, cx| {
                people.busy = false;
                match done {
                    Ok(done) => then(people, done, cx),
                    Err(text) => people.fault = Some(text),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.place(cx) else { return };
        let is_owner = place.role == Role::Owner;
        let work = cloud(cx).update(cx, |cloud, cx| {
            cloud.ask(cx, |sync| async move {
                let members = sync.members(&place.id).await?;
                let links = if is_owner { sync.links(&place.id).await? } else { Vec::new() };
                Ok((members, links))
            })
        });
        self.work = Some(cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |people, cx| {
                match done {
                    Ok((members, links)) => (people.members, people.links) = (members, links),
                    Err(text) => people.fault = Some(text),
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn invite(&mut self, cx: &mut Context<Self>) {
        let (Some(space), email, role) = (self.space.clone(), self.email.read(cx).value().trim().to_string(), self.role) else { return };
        if email.is_empty() {
            return;
        }
        let start = |cloud: &mut Cloud, cx: &mut Context<Cloud>| {
            cloud.ask(cx, move |sync| async move {
                let person = sync.find_person(&email).await?;
                sync.add_member(&space, &person, role).await?;
                Ok(person.name)
            })
        };
        self.run(cx, start, |people, name, cx| {
            people.note = Some(tf("{} is invited and has to accept.", &[&name]).into());
            people.reload(cx);
        });
    }

    fn told(&self, c: &Colors) -> Option<Div> {
        let bad = self.fault.is_some();
        let text = self.fault.clone().map(SharedString::from).or(self.note.clone())?;
        Some(words(text, c).pt(px(9.)).when(bad, |line| line.text_color(c.danger)))
    }

    fn start(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let shelf = cloud(cx);
        let signed = shelf.read(cx).sync.as_ref().is_some_and(|sync| sync.me().is_some());
        let root = book(cx).read(cx).vault.as_ref().map(|vault| vault.root.clone()).unwrap_or_default();
        let on = shelf.read(cx).share_at(&root, cx).is_some_and(|share| share.on);
        let (text, label) = match (signed, on) {
            (false, _) => (t("To share a notebook you need an account."), Some(t("Sign in or create an account"))),
            (true, false) => (t("To share this notebook, it has to be synced first."), Some(t("Turn on the sync"))),
            (true, true) => (t("One moment, the notebook is being connected …"), None),
        };
        let button = label.map(|label| {
            main_button("share-start", label, c).mt(px(16.)).on_click(cx.listener(move |people, _, _, cx| {
                if signed {
                    let root = root.clone();
                    people.run(cx, |cloud, cx| cloud.turn_on(root, cx), |_, (), _| {});
                } else {
                    cx.emit(Ask::Run("app.sync"));
                }
            }))
        });
        div().child(words(text, c)).children(button)
    }

    fn inviting(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let roles = [(t("Can edit"), Role::Editor), (t("Can only read"), Role::Viewer)].map(|(label, role)| {
            choice(label, self.role == role, c).on_click(cx.listener(move |people, _, _, cx| {
                people.role = role;
                cx.notify();
            }))
        });
        let input = Input::new(&self.email).appearance(false).bordered(false).focus_bordered(false);
        let button = main_button("invite", t("Invite"), c)
            .when(self.busy, |button| button.opacity(0.6))
            .on_click(cx.listener(|people, _, _, cx| people.invite(cx)));
        div()
            .child(div().pb(px(12.)).flex().child(choices(c).children(roles)))
            .child(div().flex().gap(px(9.)).child(frame(c).flex_1().child(input)).child(button))
            .children(self.told(c))
            .child(self.linking(c, cx))
    }
}

impl Render for People {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let place = self.place(cx);
        let name = book(cx).read(cx).vault.as_ref().map(|vault| vault.name()).unwrap_or_default();
        let is_owner = place.as_ref().is_some_and(|place| place.role == Role::Owner);
        let head = div()
            .h(px(54.))
            .pl(px(20.))
            .pr(px(12.))
            .flex()
            .flex_none()
            .items_center()
            .child(div().flex_1().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(tf("Share “{}”", &[&name])))
            .child(small_icon("people-x", "x", &c).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close))));
        let body = div().id("people").flex_1().min_h_0().px(px(20.)).pb(px(20.)).overflow_y_scroll();
        let body = match place {
            None => body.child(self.start(&c, cx)),
            Some(place) => body
                .when(is_owner, |body| body.child(self.inviting(&c, cx)))
                .when(!is_owner, |body| body.child(words(tf("This notebook belongs to {}.", &[&place.owner]), &c)).children(self.told(&c)))
                .child(div().pt(px(18.)).pb(px(2.)).child(heading(t("People"), &c)))
                .children(self.rows(is_owner, &c, cx))
                .when(!is_owner, |body| {
                    let sure = self.sure == Some(0);
                    let label = if sure { t("Really leave?") } else { t("Leave the notebook") };
                    let leave = quiet_button("leave", label, &c).when(sure, |button| button.text_color(c.danger));
                    body.child(div().pt(px(16.)).flex().child(leave.on_click(cx.listener(|people, _, _, cx| people.leave(cx)))))
                }),
        };
        card(&c).w(px(560.)).max_h(px(620.)).flex().flex_col().child(head).child(body)
    }
}
