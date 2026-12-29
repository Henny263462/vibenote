use super::Ask;
use super::widgets::{card, choice, choices, heading, icon, small_icon, tip};
use crate::book::book;
use crate::commands::{COMMANDS, Command, keys_of, match_keys, pressed, spell};
use crate::renew::{VERSION, renew};
use crate::saved::Look;
use crate::theme::{self, Colors, colors};
use gpui::{Context, Div, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, SharedString, Stateful, Subscription, Window, div, prelude::*, px};
use vibenote_core::model::Paper;

const PARTS: &[(&str, &str)] = &[
    ("palette", "Aussehen"),
    ("keyboard", "Tastatur"),
    ("download", "Updates"),
    ("plug", "Erweiterungen"),
    ("sync", "Abgleich"),
    ("info", "Über VibeNote"),
];

pub struct Settings {
    part: usize,
    catch: Option<&'static str>,
    clash: Option<(&'static str, String)>,
    focus: FocusHandle,
    _watch: Subscription,
}

impl EventEmitter<Ask> for Settings {}

impl Settings {
    pub fn new(part: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self { part, catch: None, clash: None, focus, _watch: cx.observe(&renew(cx), |_, _, cx| cx.notify()) }
    }

    pub(super) fn line(&self, title: impl Into<SharedString>, note: impl Into<SharedString>, c: &Colors, control: impl IntoElement) -> Div {
        let (title, note) = (title.into(), note.into());
        div()
            .py(px(13.))
            .flex()
            .items_center()
            .gap(px(20.))
            .border_b_1()
            .border_color(c.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(title))
                    .when(!note.is_empty(), |text| text.child(div().text_size(px(12.5)).line_height(px(18.)).text_color(c.low).child(note))),
            )
            .child(control)
    }

    fn look(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let saved = book(cx).read(cx).saved.clone();
        let looks = [("System", Look::System), ("Dunkel", Look::Dark), ("Hell", Look::Light)].map(|(label, look)| {
            choice(label, saved.look == look, c).on_click(cx.listener(move |_, _, window, cx| {
                book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.look = look));
                theme::apply(look, window, cx);
            }))
        });
        let sizes = [("Klein", 0.9), ("Normal", 1.), ("Groß", 1.12), ("Sehr groß", 1.27)].map(|(label, size)| {
            choice(label, (saved.letters - size).abs() < 0.01, c)
                .on_click(cx.listener(move |_, _, _, cx| book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.letters = size))))
        });
        let papers = [("Leer", Paper::Plain), ("Punkte", Paper::Dots), ("Karos", Paper::Grid), ("Linien", Paper::Lines)].map(|(label, paper)| {
            choice(label, saved.paper == paper, c)
                .on_click(cx.listener(move |_, _, _, cx| book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.paper = paper))))
        });
        div()
            .child(self.line("Farben", "", c, choices(c).children(looks)))
            .child(self.line("Schriftgröße im Text", "", c, choices(c).children(sizes)))
            .child(self.line("Papier für neue Seiten", "Lässt sich auf jeder Seite einzeln ändern.", c, choices(c).children(papers)))
    }

    fn keys(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let own = book(cx).read(cx).saved.keys.clone();
        let rows: Vec<Stateful<Div>> = COMMANDS.iter().map(|command| self.key_row(command, &own, c, cx)).collect();
        div()
            .child(
                div()
                    .pb(px(8.))
                    .text_size(px(12.5))
                    .text_color(c.low)
                    .child("Klick auf ein Kürzel und drück die neue Kombination. Entf nimmt es weg, Esc bricht ab."),
            )
            .children(rows)
    }

    fn key_row(
        &self,
        command: &'static Command,
        own: &std::collections::BTreeMap<String, String>,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, keys) = (command.id, keys_of(command, own));
        let waits = self.catch == Some(id);
        let clash = self.clash.as_ref().filter(|(other, _)| *other == id).map(|(_, text)| text.clone());
        let label = match () {
            _ if waits => "Taste drücken …".to_string(),
            _ if keys.is_empty() => "keins".into(),
            _ => spell(&keys),
        };
        let hover = c.track;
        div()
            .id(id)
            .h(px(36.))
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(px(13.))
            .child(icon(command.icon, 15., c.low))
            .child(div().flex_1().min_w_0().truncate().child(command.title))
            .children(clash.map(|text| div().text_size(px(12.)).text_color(c.danger).child(text)))
            .when(own.contains_key(id), |row| {
                row.child(
                    small_icon(SharedString::from(format!("{id}-back")), "restore", c)
                        .size(px(24.))
                        .tooltip(tip("Standard wiederherstellen", ""))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            book(cx).update(cx, |book, cx| book.set(cx, |saved| drop(saved.keys.remove(id))));
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .id(SharedString::from(format!("{id}-keys")))
                    .h(px(26.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(7.))
                    .bg(if waits { c.soft } else { c.hover })
                    .text_size(px(12.))
                    .text_color(if waits {
                        c.accent
                    } else if keys.is_empty() {
                        c.low
                    } else {
                        c.text
                    })
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(label)
                    .on_click(cx.listener(move |settings, _, window, cx| {
                        let focus = settings.focus.clone();
                        window.focus(&focus, cx);
                        (settings.catch, settings.clash) = (Some(id), None);
                        cx.notify();
                    })),
            )
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.catch else { return };
        cx.stop_propagation();
        let stroke = &event.keystroke;
        let held = stroke.modifiers;
        let new = match stroke.key.as_str() {
            "control" | "shift" | "alt" | "platform" | "function" => return,
            "escape" => {
                self.catch = None;
                return cx.notify();
            }
            "delete" | "backspace" if !held.modified() => String::new(),
            key if !held.control && !held.alt && !(key.len() > 1 && key.starts_with('f')) => return,
            _ => pressed(stroke),
        };
        self.catch = None;
        let taken = match_keys(stroke, &book(cx).read(cx).saved.keys).filter(|other| *other != id && !new.is_empty());
        self.clash = taken.and_then(crate::commands::find).map(|other| (id, format!("schon vergeben: {}", other.title)));
        if self.clash.is_none() {
            book(cx).update(cx, |book, cx| book.set(cx, |saved| drop(saved.keys.insert(id.into(), new))));
        }
        cx.notify();
    }

    fn text(&self, lines: &[&str], c: &Colors) -> Div {
        div()
            .pt(px(6.))
            .flex()
            .flex_col()
            .gap(px(11.))
            .text_size(px(13.5))
            .line_height(px(21.))
            .text_color(c.mid)
            .children(lines.iter().map(|line| div().child(line.to_string())))
    }

    fn part(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        match self.part {
            0 => self.look(c, cx),
            1 => self.keys(c, cx),
            2 => self.updates(c, cx),
            3 => self.text(
                &[
                    "Erweiterungen kommen in einer späteren Version.",
                    "Geplant sind kleine WebAssembly-Module, die abgeschottet laufen und nur bekommen, was du ihnen erlaubst: eigene Befehle, Seitenansichten, Codeblöcke und Importe.",
                    "Der Plan steht im Projekt unter docs/PLUGINS.md.",
                ],
                c,
            ),
            4 => self.text(
                &[
                    "Der Abgleich zwischen Geräten kommt in einer späteren Version, mit einem eigenen Server zum Selbsthosten.",
                    "Dein Notizbuch ist ein normaler Ordner. Bis dahin funktioniert jeder Dienst, der Ordner abgleicht. VibeNote bemerkt fremde Änderungen und überschreibt sie nicht.",
                    "Der Plan steht im Projekt unter docs/SYNC.md.",
                ],
                c,
            ),
            _ => self.text(
                &[
                    &format!("VibeNote {VERSION}"),
                    "Freie Software unter der AGPL 3.0, komplett in Rust geschrieben.",
                    "Schriften: Inter und JetBrains Mono (SIL Open Font License). Symbole: Lucide (ISC).",
                    "VibeNote fragt nur bei GitHub nach neuen Versionen. Das lässt sich unter Updates abschalten. Deine Notizen verlassen den Rechner nicht.",
                ],
                c,
            ),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let hover = c.hover;
        let parts: Vec<_> = PARTS
            .iter()
            .enumerate()
            .map(|(index, (name, label))| {
                let on = index == self.part;
                div()
                    .id(("part", index))
                    .h(px(34.))
                    .px(px(11.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_size(px(13.5))
                    .text_color(if on { c.text } else { c.mid })
                    .when(on, |row| row.bg(c.hover))
                    .hover(move |style| style.bg(hover))
                    .child(icon(name, 16., if on { c.accent } else { c.low }))
                    .child(*label)
                    .on_click(cx.listener(move |settings, _, _, cx| {
                        (settings.part, settings.catch) = (index, None);
                        cx.notify();
                    }))
            })
            .collect();
        card(&c)
            .w(px(860.))
            .h(px(580.))
            .flex()
            .overflow_hidden()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .child(
                div()
                    .w(px(205.))
                    .h_full()
                    .flex_none()
                    .p(px(12.))
                    .border_r_1()
                    .border_color(c.line)
                    .child(div().px(px(11.)).pt(px(5.)).pb(px(10.)).child(heading("Einstellungen", &c)))
                    .children(parts),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(56.))
                            .pl(px(26.))
                            .pr(px(14.))
                            .flex()
                            .flex_none()
                            .items_center()
                            .child(div().flex_1().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(PARTS[self.part].1))
                            .child(small_icon("settings-x", "x", &c).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close)))),
                    )
                    .child(div().id(("body", self.part)).flex_1().min_h_0().px(px(26.)).pb(px(20.)).overflow_y_scroll().child(self.part(&c, cx))),
            )
    }
}
