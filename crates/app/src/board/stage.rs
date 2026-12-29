use super::Board;
use super::maker::{LETTERS, hole};
use super::signs::GROUPS;
use crate::formula::marks;
use crate::pointer::shield;
use crate::theme::Colors;
use crate::ui::widgets::{card, small_icon, tip};
use gpui::{Bounds, Context, Div, FontWeight, MouseButton, SharedString, Stateful, Window, canvas, div, fill, img, point, prelude::*, px, size};
use vibenote_lang::t;

const WIDE: f32 = 540.;

fn face(latex: &str) -> String {
    vibenote_core::math::Editor::new(latex).shown(&[], &|_| "\\textcolor{#9aa0a8}{\\square}".into())
}

impl Board {
    pub(super) fn maker_card(&mut self, c: &Colors, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let maker = self.maker.as_ref()?;
        let id = Self::sheet_key(&self.edit.as_ref()?.place).to_string();
        let laid = self.sheets.get(&id)?;
        let origin = self.dot(self.origin(&self.edit.as_ref()?.place)?);
        let line = laid.sheet.chunk(maker.found.whole.start)?.caret(maker.found.whole.start) + origin - self.area.origin;
        let (tab, table) = (maker.tab, maker.editor.in_table());
        let under = line.bottom() + px(330.) < self.area.size.height || line.top() < px(330.);
        let left = line.left().min(self.area.size.width - px(WIDE + 16.)).max(px(8.));
        let stage = self.stage(c, window, cx)?;
        let hover = c.hover;
        let tabs: Vec<_> = GROUPS
            .iter()
            .enumerate()
            .map(|(index, (name, ..))| {
                div()
                    .id(*name)
                    .h(px(26.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_color(if index == tab { c.text } else { c.mid })
                    .when(index == tab, |tab| tab.bg(c.hover))
                    .hover(move |style| style.bg(hover))
                    .child(t(name))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |board, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(maker) = &mut board.maker {
                                maker.tab = index;
                            }
                            cx.notify();
                        }),
                    )
            })
            .collect();
        let (_, wide, list) = GROUPS[tab.min(GROUPS.len() - 1)];
        let keys: Vec<_> = list.iter().map(|latex| self.maker_button(latex, wide, c, window, cx)).collect();
        let grow = |id: &'static str, label: &'static str, column: bool, cx: &mut Context<Self>| {
            small_icon(id, if column { "columns" } else { "rows" }, c).size(px(26.)).tooltip(tip(label, "")).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |board, _, _, cx| {
                    cx.stop_propagation();
                    board.with_maker(cx, |editor| editor.grow(column));
                }),
            )
        };
        let text = |id: &'static str, label: &'static str| {
            div().id(id).h(px(26.)).px(px(10.)).flex().flex_none().items_center().rounded(px(7.)).cursor_pointer().child(label)
        };
        let source = text("latex", "LaTeX").text_color(c.mid).hover(move |style| style.bg(hover)).on_mouse_down(
            MouseButton::Left,
            cx.listener(|board, _, _, cx| {
                cx.stop_propagation();
                let at = board.maker.as_ref().map(|maker| maker.found.inner.end);
                board.close_maker(cx);
                if let Some(at) = at {
                    board.alter(false, cx, |buffer| buffer.go(at, false));
                }
            }),
        );
        let main = c.main_hover;
        let done = text("done", t("Done")).bg(c.main).text_color(c.on_main).font_weight(FontWeight::SEMIBOLD).hover(move |style| style.bg(main));
        let done = done.on_mouse_down(
            MouseButton::Left,
            cx.listener(|board, _, _, cx| {
                cx.stop_propagation();
                board.close_maker(cx);
            }),
        );
        let foot = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(div().flex_1().min_w_0().truncate().text_color(c.low).child(t("Just type: / fraction, ^ power, sqrt, pi, sum …")))
            .when(table, |foot| foot.child(grow("grow-row", t("Add a row"), false, cx)).child(grow("grow-column", t("Add a column"), true, cx)))
            .child(source)
            .child(done);
        let body = card(c)
            .relative()
            .occlude()
            .child(shield())
            .w(px(WIDE))
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(7.))
            .text_size(px(12.5))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(stage)
            .child(div().flex().gap(px(2.)).children(tabs))
            .child(div().id("signs").max_h(px(150.)).overflow_y_scroll().flex().flex_wrap().gap(px(3.)).children(keys))
            .child(foot);
        let place = div().absolute().left(left);
        Some(if under {
            place.top(line.bottom() + px(10.)).child(body)
        } else {
            place.bottom(self.area.size.height - line.top() + px(10.)).child(body)
        })
    }

    fn maker_button(&mut self, latex: &'static str, wide: bool, c: &Colors, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let shown = if let Some(rest) = latex.strip_prefix("{}") {
            format!("\\textcolor{{#9aa0a8}}{{\\square}}{}", &face(rest.trim_start())[2..])
        } else {
            face(latex)
        };
        let letters = if latex.contains("\\begin") { 9. } else { 14. };
        let image = self.pictures.formula(&shown, latex.starts_with("\\sum") || wide, px(letters), c.text.into(), window);
        let hover = c.hover;
        div()
            .id(latex)
            .h(px(if wide { 52. } else { 38. }))
            .px(px(if wide { 12. } else { 4. }))
            .min_w(px(41.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .border_1()
            .border_color(c.line)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .children(image.map(|(image, area, _)| img(image).w(area.width).h(area.height)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |board, _, _, cx| {
                    cx.stop_propagation();
                    let latex = latex.strip_prefix("{}").unwrap_or(latex);
                    board.with_maker(cx, |editor| editor.put(latex));
                }),
            )
    }

    fn stage(&mut self, c: &Colors, window: &Window, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let maker = self.maker.as_ref()?;
        let editor = &maker.editor;
        let shown = editor.shown(&[], &|_| hole(false));
        let shown = if editor.root.is_empty() { hole(true) } else { shown };
        let mut from = editor.place.clone();
        from.at = editor.chosen().map_or(from.at, |range| range.start);
        let mut to = from.clone();
        to.at = editor.chosen().map_or(to.at, |range| range.end);
        let near = |place| marks(&editor.shown(&[place], &hole), px(LETTERS)).into_iter().next();
        let (from, to) = (near(&from), near(&to).filter(|_| editor.chosen().is_some()));
        let (lit, spot, stage) = (self.lit, maker.stage.clone(), *c);
        let Some((image, area, _)) = self.pictures.formula(&shown, true, px(LETTERS), c.text.into(), window) else {
            return Some(div().id("stage").h(px(70.)).p(px(12.)).text_color(c.danger).child(SharedString::from(shown)));
        };
        let scale = ((WIDE - 60.) / area.width.as_f32()).min(1.);
        if let Some(maker) = &mut self.maker {
            maker.scale = scale;
        }
        let area = size(area.width * scale, area.height * scale);
        let caret = canvas(
            move |bounds, _, _| spot.set(bounds),
            move |bounds, _, window, _| {
                let Some(from) = from else { return };
                let place = |mark: Bounds<gpui::Pixels>, wide| {
                    Bounds::new(bounds.origin + point(mark.left() * scale, mark.top() * scale), size(wide, mark.size.height * scale))
                };
                if let Some(to) = to {
                    let mut pick = place(from, (to.left() - from.left()) * scale);
                    pick.size.height = pick.size.height.max(to.size.height * scale);
                    window.paint_quad(fill(pick, stage.pick));
                } else if lit {
                    window.paint_quad(fill(place(from, px(2.)), stage.main).corner_radii(px(1.)));
                }
            },
        );
        let formula =
            div().relative().w(area.width).h(area.height).child(img(image).size_full()).child(caret.absolute().top_0().left_0().size_full());
        Some(
            div()
                .id("stage")
                .min_h(px(72.))
                .py(px(12.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .bg(c.code)
                .cursor_text()
                .child(formula)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|board, event: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        board.click_maker(event.position, cx);
                    }),
                ),
        )
    }
}
