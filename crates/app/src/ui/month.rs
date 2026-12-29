use super::when::When;
use super::widgets::small_icon;
use crate::theme::Colors;
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px};
use vibenote_core::tasks::{Date, Time, WEEK, month_label, shift};
use vibenote_lang::t;

const CELL: f32 = 38.;

pub(super) fn time_of(text: &str) -> Option<Time> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let (hour, minute) = match text.trim().split_once([':', '.', ' ']) {
        Some((hour, minute)) => (hour.trim(), minute.trim()),
        None if digits.len() > 2 => digits.split_at(digits.len() - 2),
        None => (digits.as_str(), "0"),
    };
    Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

impl When {
    fn day(&self, day: Date, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (on, own) = (self.plan.due == Some(day), day.month() == self.month.month());
        let hover = if on { c.main_hover } else { c.hover };
        let color: gpui::Hsla = match () {
            _ if on => c.on_main,
            _ if day == self.today => c.accent.into(),
            _ if !own || day < self.today => c.low.into(),
            _ => c.text.into(),
        };
        div()
            .id(("day", day.day_of_year() as usize))
            .size(px(CELL - 4.))
            .m(px(2.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .text_size(px(13.))
            .text_color(color)
            .when(day == self.today, |cell| cell.font_weight(FontWeight::BOLD))
            .when(on, |cell| cell.bg(c.main))
            .when(!own && !on, |cell| cell.opacity(0.55))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(day.day().to_string())
            .on_click(cx.listener(move |when, event: &gpui::ClickEvent, window, cx| {
                when.aim(Some(day), window, cx);
                if event.click_count() > 1 {
                    when.done(cx);
                }
            }))
    }

    pub(super) fn calendar(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let turn = |id: &'static str, name: &str, by: i32, cx: &mut Context<Self>| {
            small_icon(id, name, c).on_click(cx.listener(move |when, _, _, cx| {
                let away = if by > 0 { when.month.last_of_month().tomorrow() } else { when.month.yesterday() };
                when.month = away.unwrap_or(when.month).first_of_month();
                cx.notify();
            }))
        };
        let start = shift(self.month, -i64::from(self.month.weekday().to_monday_zero_offset()));
        let names = WEEK.map(|name| div().w(px(CELL)).text_center().text_size(px(11.5)).text_color(c.low).child(t(name)));
        let mut weeks = Vec::new();
        for week in 0..6 {
            let days: Vec<_> = (0..7).map(|day| self.day(shift(start, week * 7 + day), c, cx)).collect();
            weeks.push(div().flex().children(days));
        }
        div()
            .w(px(CELL * 7.))
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_center()
                    .pl(px(9.))
                    .pb(px(8.))
                    .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(month_label(self.month)))
                    .child(turn("before", "left", -1, cx))
                    .child(turn("after", "right", 1, cx)),
            )
            .child(div().flex().pb(px(2.)).children(names))
            .children(weeks)
    }
}
