use super::Ask;
use super::side::Side;
use super::widgets::icon;
use crate::book::book;
use crate::theme::{Colors, colors};
use gpui::{
    ClickEvent, Context, DragMoveEvent, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, ScrollStrategy, SharedString, Stateful, Window, div,
    prelude::*, px, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};
use vibenote_core::vault::{Form, Node, split};
use vibenote_lang::t;

#[derive(Clone)]
pub struct Row {
    path: String,
    name: SharedString,
    form: Form,
    depth: usize,
    open: bool,
    color: Option<String>,
    icon: Option<String>,
}

#[derive(Clone)]
pub struct Carried(pub String, SharedString);

#[derive(Clone, PartialEq)]
pub struct Lands {
    path: String,
    into: bool,
}

impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        div().pt(px(16.)).pl(px(26.)).child(
            div()
                .px(px(12.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(c.panel)
                .border_1()
                .border_color(c.line)
                .shadow_md()
                .text_size(px(13.))
                .text_color(c.text)
                .child(self.1.clone()),
        )
    }
}

fn flatten(node: &Node, depth: usize, shut: &[String], out: &mut Vec<Row>) {
    for child in &node.children {
        let folder = child.form == Form::Folder;
        let open = folder && !shut.contains(&child.path);
        out.push(Row {
            path: child.path.clone(),
            name: child.name.clone().into(),
            form: child.form,
            depth: depth + child.level as usize,
            open,
            color: child.color.clone(),
            icon: child.icon.clone(),
        });
        if open {
            flatten(child, depth + 1, shut, out);
        }
    }
}

impl Side {
    fn rows(&self, cx: &Context<Self>) -> Vec<Row> {
        let shelf = book(cx).read(cx);
        let mut rows = Vec::new();
        flatten(&shelf.tree, 0, &shelf.saved.desk_now().shut, &mut rows);
        rows
    }

    pub(super) fn reveal(&mut self, cx: &mut Context<Self>) {
        let Some(here) = self.here.clone() else { return };
        let above = |folder: &String| here.strip_prefix(folder.as_str()).is_some_and(|rest| rest.starts_with('/'));
        if book(cx).read(cx).saved.desk_now().shut.iter().any(above) {
            book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.desk().shut.retain(|folder| !above(folder))));
        }
        if let Some(index) = self.rows(cx).iter().position(|row| row.path == here) {
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }

    fn fold(&mut self, path: &str, cx: &mut Context<Self>) {
        book(cx).update(cx, |book, cx| {
            book.set(cx, |saved| {
                let shut = &mut saved.desk().shut;
                match shut.iter().position(|other| other == path) {
                    Some(index) => drop(shut.remove(index)),
                    None => shut.push(path.into()),
                }
            });
        });
    }

    pub fn renames(&self) -> Option<&str> {
        self.rename.as_ref().map(|(path, ..)| path.as_str())
    }

    pub fn start_rename(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = book(cx).read(cx).tree.find(path).map(|node| node.name.clone()).unwrap_or_default();
        let state = cx.new(|cx| InputState::new(window, cx).default_value(name));
        state.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        let watch = cx.subscribe_in(&state, window, |side, state, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur)
                && let Some((path, ..)) = side.rename.take()
            {
                let new = state.read(cx).value().trim().to_string();
                let old = book(cx).read(cx).tree.find(&path).map(|node| node.name.clone());
                if !new.is_empty() && old.as_ref() != Some(&new) {
                    cx.emit(Ask::Rename(path, new));
                }
                if matches!(event, InputEvent::PressEnter { .. }) {
                    cx.emit(Ask::Focus);
                }
                cx.notify();
            }
        });
        self.rename = Some((path.into(), state, watch));
        if let Some(index) = self.rows(cx).iter().position(|row| row.path == path) {
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn drop_on(&mut self, carried: &Carried, cx: &mut Context<Self>) {
        let Some(lands) = self.lands.take() else { return };
        let from = carried.0.clone();
        if lands.path == from {
            return;
        }
        let (folder, before) =
            if lands.into { (lands.path.clone(), None) } else { (split(&lands.path).0.to_string(), Some(split(&lands.path).1.to_string())) };
        cx.emit(Ask::Place(from, folder, before));
        cx.notify();
    }

    pub(super) fn tree(&self, c: &Colors, _: &mut Window, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let rows = self.rows(cx);
        let empty = rows.is_empty();
        let list = uniform_list(
            "tree",
            rows.len(),
            cx.processor(move |side, range: std::ops::Range<usize>, _, cx| {
                let c = colors(cx);
                rows[range.clone()].iter().zip(range).map(|(row, index)| side.row(index, row, &c, cx)).collect::<Vec<_>>()
            }),
        );
        div()
            .id("tree-space")
            .flex_1()
            .min_h_0()
            .child(list.size_full().track_scroll(&self.scroll))
            .on_mouse_down(MouseButton::Right, cx.listener(|_, event: &MouseDownEvent, _, cx| cx.emit(Ask::Menu(event.position, String::new()))))
            .on_drop(cx.listener(|side, carried: &Carried, _, cx| {
                side.lands = Some(Lands { path: String::new(), into: true });
                side.drop_on(carried, cx);
            }))
            .when(empty, |tree| tree.child(div().absolute().px(px(9.)).pt(px(6.)).text_size(px(12.5)).text_color(c.low).child(t("No pages yet"))))
    }

    fn row(&self, index: usize, row: &Row, c: &Colors, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let folder = row.form == Form::Folder;
        let here = self.here.as_ref() == Some(&row.path);
        let tint = row.color.as_deref().and_then(|color| gpui::Rgba::try_from(color).ok());
        let known = row.icon.as_deref().filter(|name| crate::assets::ICONS.iter().any(|(path, _)| *path == format!("icons/{name}.svg")));
        let symbol = known.unwrap_or(match row.form {
            Form::Folder => "folder",
            Form::Board => "page",
            Form::Doc => "doc",
        });
        let shade = if folder {
            tint.unwrap_or(c.mid)
        } else if here {
            c.accent
        } else {
            c.low
        };
        let lands = self.lands.as_ref().filter(|lands| lands.path == row.path && cx.has_active_drag());
        let (path, fold, menu, aim) = (row.path.clone(), row.path.clone(), row.path.clone(), row.path.clone());
        let (hover, main, soft) = (c.hover, c.main, c.soft);
        let name = match self.rename.as_ref().filter(|(path, ..)| *path == row.path) {
            Some((_, state, _)) => div()
                .flex_1()
                .min_w_0()
                .rounded(px(5.))
                .bg(c.panel)
                .border_1()
                .border_color(c.main)
                .occlude()
                .capture_key_down(cx.listener(|side, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" {
                        side.rename = None;
                        cx.stop_propagation();
                        cx.emit(Ask::Focus);
                        cx.notify();
                    }
                }))
                .child(Input::new(state).appearance(false).bordered(false).focus_bordered(false).h(px(22.)))
                .into_any_element(),
            None => div().flex_1().min_w_0().truncate().child(row.name.clone()).into_any_element(),
        };
        div()
            .id(("row", index))
            .w_full()
            .h(px(28.))
            .pl(px(5. + 15. * row.depth as f32))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(13.))
            .when(folder, |row| row.font_weight(FontWeight::MEDIUM))
            .text_color(if here || folder { c.text } else { c.mid })
            .when(here, |row| row.bg(c.hover))
            .hover(move |style| style.bg(hover))
            .when(lands.is_some_and(|lands| lands.into), |row| row.bg(soft))
            .relative()
            .when(lands.is_some_and(|lands| !lands.into), |row| {
                row.child(div().absolute().top(px(-1.)).left(px(4.)).right(px(4.)).h(px(2.)).bg(main))
            })
            .child(div().id(("fold", index)).size(px(16.)).flex().flex_none().items_center().justify_center().when(folder, |arrow| {
                arrow.child(icon(if row.open { "down" } else { "right" }, 12., c.low)).on_click(cx.listener(move |side, _, _, cx| {
                    cx.stop_propagation();
                    side.fold(&fold, cx);
                }))
            }))
            .child(icon(symbol, 15., shade))
            .child(name)
            .on_click(cx.listener(move |side, event: &ClickEvent, window, cx| match event.click_count() {
                2 => side.start_rename(&path, window, cx),
                _ if folder => side.fold(&path, cx),
                _ => cx.emit(Ask::Open(path.clone(), event.modifiers().control)),
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(Ask::Menu(event.position, menu.clone()));
                }),
            )
            .on_drag(Carried(row.path.clone(), row.name.clone()), |carried, _, _, cx| cx.new(|_| carried.clone()))
            .on_drag_move(cx.listener(move |side, event: &DragMoveEvent<Carried>, _, cx| {
                if !event.bounds.contains(&event.event.position) {
                    return;
                }
                let deep = event.event.position.y - event.bounds.top();
                let lands = Lands { path: aim.clone(), into: folder && deep > px(9.) };
                if side.lands.as_ref() != Some(&lands) {
                    side.lands = Some(lands);
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|side, carried: &Carried, _, cx| {
                cx.stop_propagation();
                side.drop_on(carried, cx);
            }))
    }
}
