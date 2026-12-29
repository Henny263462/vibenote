use super::Ask;
use super::tasks::{Row, Tasks};
use super::widgets::{icon, tip};
use crate::sheet::{high_color, stamp_of};
use crate::theme::Colors;
use gpui::{Context, Div, Hsla, Stateful, div, prelude::*, px};
use vibenote_core::tasks::{Date, Sign};
use vibenote_lang::t;

impl Tasks {
    fn check(&self, row: &Row, index: usize, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (chore, done, line) = (row.chore.clone(), row.done, c.main);
        let mark = div().size(px(17.)).flex().items_center().justify_center().rounded(px(5.)).border_1();
        let mark = if done { mark.bg(c.main).border_color(c.main).child(icon("check", 12., c.on_main)) } else { mark.border_color(c.low) };
        div()
            .id(("check", index))
            .size(px(28.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(mark.hover(move |style| style.border_color(line)))
            .on_click(cx.listener(move |tasks, _, _, cx| {
                cx.stop_propagation();
                tasks.flipped.insert((chore.path.clone(), chore.at), !done);
                cx.emit(Ask::Tick(chore.clone()));
                cx.notify();
            }))
    }

    pub(super) fn row(&self, row: &Row, index: usize, today: Date, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (hover, chore, plan) = (c.hover, row.chore.clone(), row.plan);
        let spot = Ask::Spot(chore.path.clone(), chore.src.clone(), chore.at, false);
        let signs = [
            plan.every.map(Sign::Every),
            plan.bell.map(|bell| if plan.due == Some(bell.date()) { Sign::Clock(bell.time()) } else { Sign::Bell(bell) }),
            plan.due.map(Sign::Due),
        ];
        let chips: Vec<_> = signs.into_iter().flatten().map(|sign| chip(sign, row.done, today, c)).collect();
        let empty = chips.is_empty();
        let set = div()
            .id(("when", index))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(5.))
            .cursor_pointer()
            .children(chips)
            .when(empty, |set| {
                set.size(px(26.)).justify_center().invisible().group_hover("task", |style| style.visible()).child(icon("calendar", 15., c.low))
            })
            .tooltip(tip(t("Due date and reminder"), ""))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(Ask::When(chore.clone(), plan));
            }));
        div()
            .id(("task", index))
            .group("task")
            .min_h(px(38.))
            .pl(px(6. + if self.pages { 22. * f32::from(row.level) } else { 0. }))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(self.check(row, index, c, cx))
            .children((plan.high != 0).then(|| icon("flag", 14., if row.done { c.low.into() } else { high_color(plan.high, c) })))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py(px(8.))
                    .text_size(px(14.))
                    .when(row.done, |text| text.line_through().text_color(c.low))
                    .child(row.chore.text.clone().unwrap_or_default()),
            )
            .child(set)
            .when(!self.pages, |line| {
                line.child(div().w(px(130.)).flex_none().text_right().truncate().text_size(px(12.)).text_color(c.low).child(row.page.clone()))
            })
            .on_click(cx.listener(move |_, event: &gpui::ClickEvent, _, cx| cx.emit(spot.clone().fresh(event.modifiers().control))))
    }
}

pub(super) fn chip(sign: Sign, done: bool, today: Date, c: &Colors) -> Div {
    let (name, label, color) = stamp_of(sign, today, c);
    let color: Hsla = if done { c.low.into() } else { color };
    div()
        .h(px(22.))
        .px(px(7.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .rounded(px(6.))
        .bg(Hsla { a: 0.13, ..color })
        .text_size(px(12.))
        .text_color(color)
        .child(icon(name, 13., color))
        .child(label)
}
