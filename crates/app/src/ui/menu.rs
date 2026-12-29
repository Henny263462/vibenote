use super::widgets::{card, icon};
use super::window::Main;
use crate::book::book;
use crate::commands::{find, keys_of, spell};
use crate::theme::Colors;
use gpui::{App, Context, Div, MouseButton, Pixels, Point, Stateful, Window, anchored, div, prelude::*, px};
use std::rc::Rc;

pub type Act = Rc<dyn Fn(&mut Main, &mut Window, &mut Context<Main>)>;

pub enum Entry {
    Row { icon: &'static str, title: String, keys: String, bad: bool, act: Act },
    Check { icon: &'static str, title: String, on: bool, act: Act },
    Split,
    Note(String),
    Dots(Vec<(gpui::Hsla, bool, Act)>),
    Colors(String),
    Icons(String),
}

pub struct Menu {
    pub at: Point<Pixels>,
    pub entries: Vec<Entry>,
    pub mark: Option<usize>,
}

impl Menu {
    pub fn new(at: Point<Pixels>, entries: Vec<Entry>) -> Self {
        Self { at, entries, mark: None }
    }

    pub fn step(&mut self, down: bool) {
        let rows: Vec<usize> = (0..self.entries.len()).filter(|index| self.entries[*index].act().is_some()).collect();
        let now = self.mark.and_then(|mark| rows.iter().position(|row| *row == mark));
        let next = match (now, down) {
            (Some(now), true) => (now + 1) % rows.len(),
            (Some(now), false) => (now + rows.len() - 1) % rows.len(),
            (None, true) => 0,
            (None, false) => rows.len().saturating_sub(1),
        };
        self.mark = rows.get(next).copied();
    }
}

const TINTS: &[&str] = &["", "#e5484d", "#f0a020", "#2fa866", "#14a3b8", "#2f7de1", "#7a5af8", "#d6409f"];
const SYMBOLS: &[&str] =
    &["", "book", "school", "work", "home", "code", "flask", "heart", "bulb", "globe", "music", "sport", "plane", "calc", "language", "atom"];

impl Entry {
    pub fn act(&self) -> Option<&Act> {
        match self {
            Self::Row { act, .. } | Self::Check { act, .. } => Some(act),
            _ => None,
        }
    }

    pub fn new(icon: &'static str, title: &str, act: impl Fn(&mut Main, &mut Window, &mut Context<Main>) + 'static) -> Self {
        Self::Row { icon, title: title.into(), keys: String::new(), bad: false, act: Rc::new(act) }
    }

    pub fn keyed(icon: &'static str, title: &str, keys: &str, act: impl Fn(&mut Main, &mut Window, &mut Context<Main>) + 'static) -> Self {
        Self::Row { icon, title: title.into(), keys: keys.into(), bad: false, act: Rc::new(act) }
    }

    pub fn bad(icon: &'static str, title: &str, act: impl Fn(&mut Main, &mut Window, &mut Context<Main>) + 'static) -> Self {
        Self::Row { icon, title: title.into(), keys: String::new(), bad: true, act: Rc::new(act) }
    }

    pub fn of(id: &'static str, cx: &App) -> Self {
        let command = find(id).expect("command");
        let keys = spell(&keys_of(command, &book(cx).read(cx).saved.keys));
        Self::Row {
            icon: command.icon,
            title: command.name().into(),
            keys,
            bad: id.ends_with("delete"),
            act: Rc::new(move |main, window, cx| main.run(id, window, cx)),
        }
    }
}

impl Main {
    pub(super) fn draw_menu(&self, menu: &Menu, c: &Colors, cx: &mut Context<Self>) -> Div {
        let rows: Vec<_> = menu
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| self.entry(index, entry, c, cx).when(menu.mark == Some(index), |row| row.bg(c.hover)))
            .collect();
        let list = card(c)
            .id("menu")
            .occlude()
            .p(px(5.))
            .w(px(296.))
            .max_h(px(620.))
            .overflow_y_scroll()
            .text_size(px(13.))
            .child(crate::pointer::shield())
            .children(rows)
            .on_mouse_down_out(cx.listener(|main, _, _, cx| {
                main.menu = None;
                cx.notify();
            }));
        div().child(anchored().position(menu.at).snap_to_window_with_margin(px(8.)).child(list))
    }

    fn entry(&self, index: usize, entry: &Entry, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let row = div().id(("entry", index));
        match entry {
            Entry::Split => row.h(px(1.)).my(px(5.)).mx(px(6.)).bg(c.line),
            Entry::Note(text) => row.px(px(8.)).py(px(5.)).text_color(c.low).child(text.clone()),
            Entry::Colors(path) => row.flex().gap(px(3.)).px(px(7.)).py(px(5.)).children(TINTS.iter().enumerate().map(|(index, tint)| {
                let path = path.clone();
                let color = gpui::Rgba::try_from(*tint).unwrap_or(c.low);
                div()
                    .id(("tint", index))
                    .size(px(25.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover({
                        let hover = c.hover;
                        move |style| style.bg(hover)
                    })
                    .child(div().size(px(15.)).rounded_full().bg(color))
                    .on_click(cx.listener(move |main, _, _, cx| main.tint(&path, Some(*tint), None, cx)))
            })),
            Entry::Dots(dots) => row.flex().gap(px(3.)).px(px(7.)).py(px(5.)).children(dots.iter().enumerate().map(|(index, (color, on, act))| {
                let (act, hover) = (act.clone(), c.hover);
                div()
                    .id(("dot", index))
                    .size(px(27.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .when(*on, |dot| dot.bg(c.track))
                    .hover(move |style| style.bg(hover))
                    .child(div().size(px(17.)).rounded(px(5.)).bg(*color))
                    .on_click(cx.listener(move |main, _, window, cx| {
                        act(main, window, cx);
                        cx.notify();
                    }))
            })),
            Entry::Icons(path) => {
                row.flex().flex_wrap().gap(px(3.)).px(px(7.)).pb(px(5.)).children(SYMBOLS.iter().enumerate().map(|(index, name)| {
                    let path = path.clone();
                    let hover = c.hover;
                    div()
                        .id(("symbol", index))
                        .size(px(25.))
                        .rounded(px(7.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .child(icon(if name.is_empty() { "folder" } else { name }, 15., c.mid))
                        .on_click(cx.listener(move |main, _, _, cx| main.tint(&path, None, Some(*name), cx)))
                }))
            }
            Entry::Check { icon: name, title, on, act } => {
                let (act, hover) = (act.clone(), c.hover);
                let color = if *on { c.text } else { c.low };
                row.h(px(28.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_color(color)
                    .hover(move |style| style.bg(hover))
                    .child(icon(name, 15., color))
                    .child(div().flex_1().min_w_0().truncate().child(title.clone()))
                    .when(*on, |row| row.child(icon("check", 14., c.accent)))
                    .on_click(cx.listener(move |main, _, window, cx| {
                        act(main, window, cx);
                        cx.notify();
                    }))
            }
            Entry::Row { icon: name, title, keys, bad, act } => {
                let (act, hover) = (act.clone(), c.hover);
                row.h(px(30.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_color(if *bad { c.danger } else { c.text })
                    .hover(move |style| style.bg(hover))
                    .child(icon(name, 15., if *bad { c.danger } else { c.low }))
                    .child(div().flex_1().min_w_0().truncate().child(title.clone()))
                    .child(div().flex_none().text_size(px(11.5)).text_color(c.low).child(keys.clone()))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.menu = None;
                        act(main, window, cx);
                        cx.notify();
                    }))
            }
        }
    }

    fn tint(&mut self, path: &str, color: Option<&str>, symbol: Option<&str>, cx: &mut Context<Self>) {
        self.menu = None;
        book(cx).update(cx, |book, cx| {
            let node = book.tree.find(path).cloned();
            let (old_color, old_icon) = node.map_or((None, None), |node| (node.color, node.icon));
            let color = color.map(str::to_string).or(old_color).filter(|color| !color.is_empty());
            let symbol = symbol.map(str::to_string).or(old_icon).filter(|name| !name.is_empty());
            book.change(cx, |vault| vault.paint(path, color.as_deref(), symbol.as_deref()))
        });
        cx.notify();
    }
}
