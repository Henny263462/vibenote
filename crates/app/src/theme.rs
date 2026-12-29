use crate::book::book;
use crate::saved::Look;
use crate::tones::{Shade, accent_of, tone_of};
use gpui::{App, Global, Hsla, Rgba, Window, WindowAppearance, rgb, rgba};
use gpui_component::{Theme, ThemeMode};

pub const FONT: &str = "Inter Variable Text";
pub const RAISED: &str = "VibeNote Raised";
pub const LOWERED: &str = "VibeNote Lowered";
pub const MONO: &str = "JetBrains Mono";

#[derive(Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub bg: Rgba,
    pub panel: Rgba,
    pub line: Rgba,
    pub hover: Rgba,
    pub text: Rgba,
    pub mid: Rgba,
    pub low: Rgba,
    pub ok: Rgba,
    pub track: Rgba,
    pub soft: Rgba,
    pub accent: Rgba,
    pub main: Rgba,
    pub main_hover: Rgba,
    pub on_main: Hsla,
    pub danger: Rgba,
    pub info: Rgba,
    pub chip: Rgba,
    pub code: Rgba,
    pub marked: Rgba,
    pub faint: Rgba,
    pub accent_line: Rgba,
    pub string: Rgba,
    pub number: Rgba,
    pub word: Rgba,
    pub call: Rgba,
    pub grid: Rgba,
    pub pick: Rgba,
}

impl Global for Colors {}

impl Colors {
    fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(0x181a1d),
            panel: rgb(0x1f2124),
            line: rgb(0x2e3238),
            hover: rgb(0x2b2f33),
            text: rgb(0xf4f6f7),
            mid: rgb(0xa3adb5),
            low: rgb(0x7c8994),
            ok: rgb(0x31c48d),
            track: rgb(0x3f444b),
            soft: rgba(0xd9501c26),
            accent: rgb(0xff8a5c),
            main: rgb(0xd9501c),
            main_hover: rgb(0xe4622f),
            on_main: gpui::white(),
            danger: rgb(0xff7b72),
            info: rgb(0x76b7ff),
            chip: rgb(0x2b2f33),
            code: rgb(0x212428),
            marked: rgba(0xffd14a42),
            faint: rgb(0x59636c),
            accent_line: rgba(0xff8a5c66),
            string: rgb(0x8fd6a4),
            number: rgb(0xf2b86b),
            word: rgb(0xc9a2ff),
            call: rgb(0x7cc4ff),
            grid: rgb(0x272a2f),
            pick: rgba(0xd9501c59),
        }
    }

    fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(0xf3f3f3),
            panel: rgb(0xfcfcfc),
            line: rgb(0xe2e2e2),
            hover: rgb(0xe9e9e9),
            text: rgb(0x1a1a1a),
            mid: rgb(0x5c5c5c),
            low: rgb(0x6c6c6c),
            ok: rgb(0x057a55),
            track: rgb(0xc9c9c9),
            soft: rgba(0xd9501c1a),
            accent: rgb(0xc2410c),
            main: rgb(0xd9501c),
            main_hover: rgb(0xc24516),
            on_main: gpui::white(),
            danger: rgb(0xc81e1e),
            info: rgb(0x1a56c4),
            chip: rgb(0xececec),
            code: rgb(0xf4f4f4),
            marked: rgba(0xffc80066),
            faint: rgb(0xa3a3a3),
            accent_line: rgba(0xc2410c59),
            string: rgb(0x13734b),
            number: rgb(0x9a5b00),
            word: rgb(0x7a3ec2),
            call: rgb(0x1766b5),
            grid: rgb(0xe9e9e9),
            pick: rgba(0xd9501c3d),
        }
    }
}

impl Colors {
    pub fn paper(accent: &str) -> Self {
        let plain = Self { panel: rgb(0xffffff), ..Self::light() };
        Rgba::try_from(accent).map_or(plain, |main| plain.accented(main))
    }

    fn shaded(mut self, shade: &Shade) -> Self {
        for color in [&mut self.bg, &mut self.panel, &mut self.line, &mut self.hover, &mut self.track, &mut self.chip, &mut self.code, &mut self.grid]
        {
            *color = shade.apply(*color, self.dark);
        }
        self
    }

    fn accented(mut self, main: Rgba) -> Self {
        let (accent, hover) = accent_of(main, self.dark, self.panel);
        (self.main, self.main_hover, self.accent) = (main, hover, accent);
        self.on_main = if crate::tones::light(main) > 0.4 { gpui::black().opacity(0.85) } else { gpui::white() };
        self.soft = Rgba { a: if self.dark { 0.17 } else { 0.12 }, ..main };
        self.pick = Rgba { a: if self.dark { 0.36 } else { 0.25 }, ..main };
        self.accent_line = Rgba { a: 0.4, ..accent };
        self
    }
}

pub fn colors(cx: &App) -> Colors {
    *cx.global::<Colors>()
}

pub fn apply(window: &mut Window, cx: &mut App) {
    let saved = &book(cx).read(cx).saved;
    let dark = match saved.look {
        Look::Dark => true,
        Look::Light => false,
        Look::System => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    };
    let base = if dark { Colors::dark() } else { Colors::light() }.shaded(tone_of(&saved.tone));
    let colors = Rgba::try_from(saved.accent.as_str()).map_or(base, |main| base.accented(main));
    cx.set_global(colors);
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, Some(window), cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = FONT.into();
    theme.colors.foreground = colors.text.into();
    theme.colors.muted_foreground = colors.low.into();
    theme.colors.background = colors.panel.into();
    theme.colors.caret = colors.main.into();
    theme.colors.selection = colors.pick.into();
    theme.colors.ring = colors.main.into();
    window.refresh();
    cx.refresh_windows();
}
