use crate::theme::Colors;
use gpui::{App, Div, Entity, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputState};
use vibenote_lang::t;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Name {
    Server,
    Email,
    Person,
    Password,
    Again,
    Code,
    Key,
    Link,
}

pub(super) struct Fields(Vec<(Name, Entity<InputState>)>);

const ALL: [Name; 8] = [Name::Server, Name::Email, Name::Person, Name::Password, Name::Again, Name::Code, Name::Key, Name::Link];

impl Fields {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let made = |name: Name, window: &mut Window, cx: &mut App| {
            let hidden = matches!(name, Name::Password | Name::Again);
            let hint = if name == Name::Link { "https://…/join#…" } else { "" };
            cx.new(|cx| {
                let mut state = InputState::new(window, cx).masked(hidden).placeholder(hint);
                if name == Name::Server {
                    state.set_value(vibesync::HOME, window, cx);
                }
                state
            })
        };
        Self(ALL.map(|name| (name, made(name, window, cx))).into())
    }

    pub fn all(&self) -> impl Iterator<Item = (Name, &Entity<InputState>)> {
        self.0.iter().map(|(name, input)| (*name, input))
    }

    pub fn input(&self, name: Name) -> &Entity<InputState> {
        let at = ALL.iter().position(|other| *other == name).unwrap_or_default();
        &self.0[at].1
    }

    pub fn text(&self, name: Name, cx: &App) -> String {
        let text = self.input(name).read(cx).value().to_string();
        if matches!(name, Name::Password | Name::Again) { text } else { text.trim().into() }
    }

    pub fn server(&self, cx: &App) -> String {
        let text = self.text(Name::Server, cx);
        match text.as_str() {
            "" => vibesync::HOME.into(),
            text if text.contains("://") => text.trim_end_matches('/').into(),
            text => format!("https://{}", text.trim_end_matches('/')),
        }
    }

    pub fn row(&self, name: Name, c: &Colors) -> Div {
        let label = match name {
            Name::Server => t("Server"),
            Name::Email => t("E-mail address"),
            Name::Person => t("Your name, others see it"),
            Name::Password => t("Password"),
            Name::Again => t("Password again"),
            Name::Code => t("Code"),
            Name::Key => t("Rescue key"),
            Name::Link => t("Link"),
        };
        let input = Input::new(self.input(name)).appearance(false).bordered(false).focus_bordered(false);
        let input = if matches!(name, Name::Password | Name::Again) { input.mask_toggle() } else { input };
        div().pt(px(12.)).child(div().pb(px(5.)).text_size(px(12.5)).text_color(c.mid).child(label)).child(frame(c).child(input))
    }
}

pub(super) fn frame(c: &Colors) -> Div {
    div().h(px(38.)).px(px(4.)).flex().items_center().rounded(px(9.)).border_1().border_color(c.line).bg(c.bg).text_size(px(13.5))
}
