use super::widgets::{icon, logo, small_icon, tip};
use super::window::{Main, Tab};
use crate::book::book;
use crate::pointer::shield;
use crate::theme::{Colors, colors};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, MouseButton, SharedString, Stateful, Window, WindowControlArea, deferred, div, prelude::*,
    px,
};

#[derive(Clone)]
struct Moved(usize, SharedString);

impl Render for Moved {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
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
            .child(self.1.clone())
    }
}

struct Bar;

impl Render for Bar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn run(id: &'static str, cx: &mut Context<Main>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<> {
    let main = cx.entity();
    move |_, window, cx| main.update(cx, |main, cx| main.run(id, window, cx))
}

impl Main {
    pub(super) fn header(&self, ready: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let tabs: Vec<_> = (0..self.tabs.len()).map(|index| self.tab(index, &c, cx)).collect();
        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .child(div().pl(px(16.)).pr(px(10.)).h_full().flex().items_center().window_control_area(WindowControlArea::Drag).child(logo(18., cx)))
            .when(ready, |header| {
                header
                    .child(small_icon("side", "side", &c).tooltip(tip("Seitenleiste", "Strg Umschalt E")).on_click(run("app.side", cx)))
                    .child(
                        small_icon("back", "back", &c)
                            .when(self.step == 0, |button| button.opacity(0.4))
                            .tooltip(tip("Zurück", "Alt ←"))
                            .on_click(run("go.back", cx)),
                    )
                    .child(
                        small_icon("on", "on", &c)
                            .when(self.step + 1 >= self.trail.len(), |button| button.opacity(0.4))
                            .tooltip(tip("Vorwärts", "Alt →"))
                            .on_click(run("go.on", cx)),
                    )
                    .child(div().flex().min_w_0().overflow_hidden().children(tabs))
                    .child(
                        div().pl(px(4.)).child(small_icon("tab-new", "plus", &c).tooltip(tip("Neue Seite", "Strg N")).on_click(run("page.new", cx))),
                    )
            })
            .child(div().flex_1().h_full().min_w(px(40.)).window_control_area(WindowControlArea::Drag))
            .children(self.update_chip(&c, cx))
            .when(ready, |header| {
                header
                    .child(small_icon("search", "search", &c).tooltip(tip("Seite öffnen", "Strg O")).on_click(run("app.open", cx)))
                    .child(small_icon("graph", "graph", &c).tooltip(tip("Netz", "Strg G")).on_click(run("app.graph", cx)))
            })
            .child(div().px(px(6.)).child(small_icon("gear", "gear", &c).tooltip(tip("Einstellungen", "Strg ,")).on_click(run("app.settings", cx))))
            .child(control("min", WindowControlArea::Min, &c))
            .child(control(if window.is_maximized() { "restore" } else { "max" }, WindowControlArea::Max, &c))
            .child(control("x", WindowControlArea::Close, &c))
    }

    fn tab(&self, index: usize, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (label, symbol): (SharedString, &str) = match &self.tabs[index] {
            Tab::Page(board, _) => (board.read(cx).title(), if board.read(cx).is_doc() { "doc" } else { "page" }),
            Tab::Net(..) => ("Netz".into(), "graph"),
        };
        let on = self.active == Some(index);
        let (color, hover, line, main) = (if on { c.text } else { c.mid }, c.hover, c.line, c.main);
        div()
            .id(("tab", index))
            .group("tab")
            .h(px(32.))
            .ml(px(4.))
            .pl(px(11.))
            .pr(px(7.))
            .flex()
            .min_w(px(70.))
            .max_w(px(210.))
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .cursor_pointer()
            .when(on, |tab| tab.bg(c.hover))
            .hover(move |style| style.bg(hover))
            .child(icon(symbol, 15., if on { c.accent } else { c.low }))
            .child(div().flex_1().min_w_0().truncate().child(label.clone()))
            .child(
                div()
                    .id(("close", index))
                    .size(px(18.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.))
                    .when(!on, |close| close.invisible().group_hover("tab", |style| style.visible()))
                    .hover(move |style| style.bg(line))
                    .child(icon("x", 12., c.low))
                    .on_click(cx.listener(move |main, _, window, cx| {
                        cx.stop_propagation();
                        main.close(index, window, cx);
                    })),
            )
            .on_click(cx.listener(move |main, _, window, cx| main.show(Some(index), window, cx)))
            .on_mouse_down(MouseButton::Middle, cx.listener(move |main, _, window, cx| main.close(index, window, cx)))
            .on_drag(Moved(index, label), |moved, _, _, cx| cx.new(|_| moved.clone()))
            .drag_over::<Moved>(move |style, _, _, _| style.border_l_2().border_color(main))
            .on_drop(cx.listener(move |main, moved: &Moved, window, cx| {
                let tab = main.tabs.remove(moved.0);
                main.tabs.insert(index.min(main.tabs.len()), tab);
                main.show(Some(index.min(main.tabs.len() - 1)), window, cx);
            }))
    }

    pub(super) fn grip(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        struct Pull;
        let line = colors(cx).main;
        div()
            .id("grip")
            .w(px(8.))
            .h_full()
            .flex_none()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .group("grip")
            .child(div().w(px(2.)).h_full().rounded_full().group_hover("grip", move |style| style.bg(line)))
            .on_drag(Pull, |_, _, _, cx| cx.new(|_| Bar))
            .on_drag_move(cx.listener(|_, event: &gpui::DragMoveEvent<Pull>, _, cx| {
                let wide = event.event.position.x.as_f32().clamp(190., 480.);
                book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.side_width = wide));
            }))
    }

    pub(super) fn covers(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        if let Some((view, _)) = &self.over {
            let shade = div()
                .id("shade")
                .absolute()
                .size_full()
                .occlude()
                .bg(gpui::black().opacity(if c.dark { 0.45 } else { 0.25 }))
                .flex()
                .justify_center()
                .on_mouse_down(MouseButton::Left, cx.listener(|main, _, window, cx| main.shut_over(window, cx)))
                .child(shield())
                .child(
                    div()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .h_full()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .child(view.clone()),
                );
            out.push(deferred(shade).with_priority(1).into_any_element());
        }
        if let Some(menu) = &self.menu {
            out.push(deferred(self.draw_menu(menu, c, cx)).with_priority(2).into_any_element());
        }
        if let Some((text, bad, _)) = &self.toast {
            let toast = div().absolute().left_0().right_0().bottom(px(76.)).flex().justify_center().child(
                div()
                    .max_w(px(560.))
                    .px(px(14.))
                    .py(px(9.))
                    .flex()
                    .gap(px(9.))
                    .items_center()
                    .rounded(px(10.))
                    .bg(c.panel)
                    .border_1()
                    .border_color(c.line)
                    .shadow_lg()
                    .text_size(px(13.))
                    .child(icon(if *bad { "warn" } else { "info" }, 16., if *bad { c.danger } else { c.accent }))
                    .child(div().min_w_0().child(text.clone())),
            );
            out.push(deferred(toast).with_priority(3).into_any_element());
        }
        out
    }
}

pub fn control(name: &'static str, area: WindowControlArea, c: &Colors) -> Stateful<Div> {
    let closes = matches!(area, WindowControlArea::Close);
    let hover = if closes { gpui::rgb(0xc42b1c) } else { c.hover };
    div()
        .id(name)
        .w(px(46.))
        .h_full()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .window_control_area(area)
        .hover(move |style| style.bg(hover))
        .child(icon(name, 15., c.mid))
}
