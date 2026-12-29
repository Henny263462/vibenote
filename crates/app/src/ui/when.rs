use super::month::time_of;
use super::widgets::{card, heading, icon, main_button, quiet_button, small_icon, tip};
use super::{Ask, Chore};
use crate::sheet::{HIGHS, high_color};
use crate::theme::{Colors, colors};
use gpui::{Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, Stateful, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use vibenote_core::tasks::{Date, Every, Plan, Time, bell_label, day_label, every_label, shift};
use vibenote_lang::{many, t};

const HOURS: [i8; 4] = [8, 12, 15, 18];
const REPEATS: [Every; 6] = [Every::Day(1), Every::Workday, Every::Week(1), Every::Week(2), Every::Month(1), Every::Year(1)];

pub struct When {
    focus: FocusHandle,
    chore: Chore,
    pub(super) plan: Plan,
    pub(super) today: Date,
    pub(super) month: Date,
    clock: Option<Time>,
    before: i64,
    input: Entity<InputState>,
    _watch: Subscription,
}

impl EventEmitter<Ask> for When {}

pub(super) fn pill(id: impl Into<gpui::ElementId>, on: bool, c: &Colors) -> Stateful<Div> {
    let hover = if on { c.soft } else { c.hover };
    div()
        .id(id)
        .h(px(28.))
        .px(px(10.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .rounded(px(8.))
        .border_1()
        .border_color(if on { c.main.into() } else { gpui::Hsla::from(c.line) })
        .text_size(px(12.5))
        .text_color(if on { c.accent } else { c.text })
        .when(on, |pill| pill.bg(c.soft))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

fn upper(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

impl When {
    pub fn new(chore: Chore, plan: Plan, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let today = vibenote_core::now().date();
        let clock = plan.bell.map(|bell| bell.time());
        let before = plan.due.zip(plan.bell).map_or(0, |(due, bell)| i64::from((due - bell.date()).get_days()).max(0));
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("00:00");
            state.set_value(clock.map(|clock| clock.strftime("%H:%M").to_string()).unwrap_or_default(), window, cx);
            state
        });
        let watch = cx.subscribe_in(&input, window, |when, input, event: &InputEvent, _, cx| match event {
            InputEvent::Change => {
                when.clock = time_of(&input.read(cx).value());
                when.settle(cx);
            }
            InputEvent::PressEnter { .. } => when.done(cx),
            _ => {}
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self { focus, chore, plan, today, month: plan.day().unwrap_or(today).first_of_month(), clock, before, input, _watch: watch }
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        if self.clock.is_some() && self.plan.due.is_none() {
            self.plan.due = Some(self.today);
        }
        self.plan.bell = self.clock.zip(self.plan.due).map(|(clock, due)| shift(due, -self.before).to_datetime(clock));
        cx.notify();
    }

    pub(super) fn aim(&mut self, day: Option<Date>, window: &mut Window, cx: &mut Context<Self>) {
        self.plan.due = day;
        match day {
            Some(day) => self.month = day.first_of_month(),
            None => self.ring(None, window, cx),
        }
        self.settle(cx);
    }

    fn ring(&mut self, clock: Option<Time>, window: &mut Window, cx: &mut Context<Self>) {
        self.clock = clock;
        let text = clock.map(|clock| clock.strftime("%H:%M").to_string()).unwrap_or_default();
        self.input.update(cx, |input, cx| input.set_value(text, window, cx));
        self.settle(cx);
    }

    pub(super) fn done(&self, cx: &mut Context<Self>) {
        cx.emit(Ask::Plan(self.chore.clone(), self.plan));
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        let by = match event.keystroke.key.as_str() {
            "left" => -1,
            "right" => 1,
            "up" => -7,
            "down" => 7,
            "enter" => return self.done(cx),
            "delete" | "backspace" => return self.aim(None, window, cx),
            _ => return,
        };
        let day = self.plan.due.map_or(self.today, |day| shift(day, by));
        self.aim(Some(day), window, cx);
        cx.stop_propagation();
    }

    fn presets(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let week = 7 - i64::from(self.today.weekday().to_monday_zero_offset());
        let list = [("Today", Some(0)), ("Tomorrow", Some(1)), ("Next week", Some(week)), ("No date", None)];
        let pills = list.into_iter().enumerate().map(|(index, (name, by))| {
            let day = by.map(|by| shift(self.today, by));
            pill(("due", index), self.plan.due == day, c).child(t(name)).on_click(cx.listener(move |when, _, window, cx| when.aim(day, window, cx)))
        });
        div().flex().flex_wrap().gap(px(6.)).children(pills.collect::<Vec<_>>())
    }

    fn bells(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let none = pill("silent", self.clock.is_none(), c).child(t("None")).on_click(cx.listener(|when, _, window, cx| when.ring(None, window, cx)));
        let hours: Vec<_> = HOURS
            .iter()
            .map(|hour| {
                let clock = Time::constant(*hour, 0, 0, 0);
                pill(("hour", *hour as usize), self.clock == Some(clock), c)
                    .child(clock.strftime("%H:%M").to_string())
                    .on_click(cx.listener(move |when, _, window, cx| when.ring(Some(clock), window, cx)))
            })
            .collect();
        let own = self.clock.is_some_and(|clock| !HOURS.iter().any(|hour| clock == Time::constant(*hour, 0, 0, 0)));
        let line = if own { c.main } else { c.line };
        let field = div()
            .w(px(74.))
            .h(px(28.))
            .px(px(2.))
            .rounded(px(8.))
            .border_1()
            .border_color(line)
            .text_size(px(12.5))
            .child(Input::new(&self.input).appearance(false).bordered(false).focus_bordered(false).h(px(26.)));
        let mut spans = vec![0, 1, 7];
        if !spans.contains(&self.before) {
            spans.push(self.before);
        }
        let spans: Vec<_> = spans
            .into_iter()
            .map(|by| {
                let label = if by == 0 { t("On the day").to_string() } else { many(by as usize, "1 day before", "{} days before") };
                pill(("before", by as usize), self.before == by, c).child(label).on_click(cx.listener(move |when, _, _, cx| {
                    when.before = by;
                    when.settle(cx);
                }))
            })
            .collect();
        let row = || div().flex().flex_wrap().gap(px(6.));
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(row().child(none).children(hours).child(field))
            .when(self.clock.is_some(), |bells| bells.child(row().children(spans)))
    }

    fn repeats(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let other = self.plan.every.filter(|every| !REPEATS.contains(every));
        let list = std::iter::once(None).chain(REPEATS.into_iter().chain(other).map(Some));
        let pills = list.enumerate().map(|(index, every)| {
            let label = every.map_or(t("Never").into(), |every| upper(&every_label(every)));
            pill(("every", index), self.plan.every == every, c).child(label).on_click(cx.listener(move |when, _, window, cx| {
                when.plan.every = every;
                if every.is_some() && when.plan.due.is_none() {
                    when.aim(Some(when.today), window, cx);
                }
                cx.notify();
            }))
        });
        div().flex().flex_wrap().gap(px(6.)).children(pills.collect::<Vec<_>>())
    }

    fn highs(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let mut list = vec![0, 2, 1, -1];
        if !list.contains(&self.plan.high) {
            list.push(self.plan.high);
        }
        let pills = list.into_iter().map(|high: i8| {
            let on = self.plan.high == high;
            let button = pill(("high", (high + 2) as usize), on, c);
            let button = match high {
                0 => button.child(t("None")),
                _ => {
                    let place = if high < 0 { high + 2 } else { high + 1 };
                    button.child(icon("flag", 14., high_color(high, c))).child(t(HIGHS[place as usize]))
                }
            };
            button.on_click(cx.listener(move |when, _, _, cx| {
                when.plan.high = high;
                cx.notify();
            }))
        });
        div().flex().flex_wrap().gap(px(6.)).children(pills.collect::<Vec<_>>())
    }

    fn told(&self) -> String {
        let due = self.plan.due.map(|due| day_label(due, self.today));
        let bell = self.plan.bell.map(|bell| bell_label(bell, self.today));
        match (due, bell) {
            (Some(due), Some(bell)) => format!("{due} · {} {bell}", t("Reminder")),
            (due, bell) => due.or(bell).unwrap_or_else(|| t("No date").into()),
        }
    }
}

impl Render for When {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let part = |name: &'static str, body: Div| div().flex().flex_col().gap(px(8.)).child(heading(t(name), &c)).child(body);
        let own = self.chore.text.clone().unwrap_or_default();
        let title = if own.is_empty() { t("Due date and reminder").to_string() } else { own };
        let head = div()
            .pl(px(22.))
            .pr(px(14.))
            .pt(px(14.))
            .pb(px(12.))
            .flex()
            .items_center()
            .child(div().flex_1().min_w_0().truncate().text_size(px(15.5)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(small_icon("shut", "x", &c).tooltip(tip(t("Close"), "Esc")).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close))));
        let options = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(part("Due", self.presets(&c, cx)))
            .child(part("Reminder", self.bells(&c, cx)))
            .child(part("Repeat", self.repeats(&c, cx)))
            .child(part("Priority", self.highs(&c, cx)));
        let clear = quiet_button("clear", t("Remove everything"), &c)
            .h(px(34.))
            .on_click(cx.listener(|when, _, _, cx| cx.emit(Ask::Plan(when.chore.clone(), Plan::default()))));
        let done = main_button("done", t("Done"), &c).h(px(34.)).on_click(cx.listener(|when, _, _, cx| when.done(cx)));
        card(&c)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .w(px(736.))
            .flex()
            .flex_col()
            .child(head)
            .child(div().px(px(20.)).pb(px(16.)).flex().gap(px(24.)).child(self.calendar(&c, cx)).child(options))
            .child(
                div()
                    .px(px(20.))
                    .py(px(12.))
                    .border_t_1()
                    .border_color(c.line)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(c.mid).child(self.told()))
                    .child(clear)
                    .child(done),
            )
    }
}
