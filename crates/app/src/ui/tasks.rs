use super::taskrows::chip;
use super::widgets::{choice, choices, icon, quiet_button};
use super::{Ask, Chore};
use crate::book::book;
use crate::theme::{Colors, colors};
use gpui::{Context, Div, Entity, EventEmitter, FontWeight, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use std::collections::HashMap;
use std::sync::Arc;
use vibenote_core::index::Index;
use vibenote_core::tasks::{Date, Plan, Sign, shift, speak, write};
use vibenote_lang::{t, tf};

const MOST: usize = 250;
const WIDE: f32 = 900.;

pub struct Tasks {
    input: Entity<InputState>,
    pub(super) pages: bool,
    done: bool,
    most: usize,
    index: Arc<Index>,
    pub(super) flipped: HashMap<(String, usize), bool>,
    _watch: [Subscription; 2],
}

pub(super) struct Row {
    pub(super) chore: Chore,
    pub(super) page: String,
    pub(super) done: bool,
    pub(super) level: u8,
    pub(super) plan: Plan,
}

struct Group {
    title: String,
    late: bool,
    page: Option<String>,
    rows: Vec<Row>,
}

impl EventEmitter<Ask> for Tasks {}

pub fn waiting(index: &Index, today: Date) -> usize {
    index.todos().iter().filter(|(_, todo)| !todo.done && todo.plan.day().is_some_and(|day| day <= today)).count()
}

fn place(day: Option<Date>, today: Date) -> (usize, &'static str) {
    let sunday = shift(today, 6 - i64::from(today.weekday().to_monday_zero_offset()));
    match day {
        None => (5, "Without a date"),
        Some(day) if day < today => (0, "Overdue"),
        Some(day) if day == today => (1, "Today"),
        Some(day) if day == shift(today, 1) => (2, "Tomorrow"),
        Some(day) if day <= sunday => (3, "This week"),
        Some(_) => (4, "Later"),
    }
}

impl Tasks {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(t("New task, for example: hand in the essay on Friday at 2:00")));
        let hear = cx.subscribe_in(&input, window, |tasks, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => tasks.add(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        let shelf = book(cx);
        let watch = cx.observe(&shelf, |tasks, shelf, cx| {
            if !Arc::ptr_eq(&tasks.index, &shelf.read(cx).index) {
                tasks.index = shelf.read(cx).index.clone();
                tasks.flipped.clear();
            }
            cx.notify();
        });
        let index = shelf.read(cx).index.clone();
        Self { input, pages: false, done: false, most: MOST, index, flipped: HashMap::new(), _watch: [hear, watch] }
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        if !text.is_empty() {
            let (own, plan) = speak(&text, vibenote_core::now().datetime());
            self.input.update(cx, |input, cx| input.set_value("", window, cx));
            cx.emit(Ask::Task(write(&own, &plan)));
        }
    }

    fn groups(&self, today: Date, cx: &Context<Self>) -> Vec<Group> {
        let mut found: Vec<((usize, String), Row)> = Vec::new();
        let order: HashMap<String, usize> = if self.pages {
            book(cx).read(cx).tree.pages().iter().enumerate().map(|(at, page)| (page.path.clone(), at)).collect()
        } else {
            HashMap::new()
        };
        for (note, todo) in self.index.todos() {
            let done = self.flipped.get(&(note.path.clone(), todo.offset)).copied().unwrap_or(todo.done);
            if todo.text.is_empty() || done && !self.done {
                continue;
            }
            let chore = Chore { path: note.path.clone(), src: todo.src.clone(), at: todo.offset, text: Some(todo.text.clone()) };
            let key = match () {
                _ if self.pages => (order.get(&note.path).copied().unwrap_or(usize::MAX - 1), note.title.clone()),
                _ if done => (6, t("Completed").to_string()),
                _ => {
                    let (at, name) = place(todo.plan.day(), today);
                    (at, t(name).to_string())
                }
            };
            found.push((key, Row { chore, page: note.title.clone(), done, level: todo.level, plan: todo.plan }));
        }
        if self.pages {
            found.sort_by(|a, b| (a.0.0, &a.1.chore.path).cmp(&(b.0.0, &b.1.chore.path)));
        } else {
            found.sort_by_key(|(key, row)| (key.0, row.plan.day(), row.plan.bell, -row.plan.high));
        }
        let mut out: Vec<Group> = Vec::new();
        for ((at, title), row) in found {
            let page = self.pages.then(|| row.chore.path.clone());
            match out.last_mut().filter(|group| group.title == title && group.page == page) {
                Some(group) => group.rows.push(row),
                None => out.push(Group { title, late: at == 0 && !self.pages, page, rows: vec![row] }),
            }
        }
        out
    }

    fn head(&self, count: usize, c: &Colors, cx: &mut Context<Self>) -> Div {
        let sort = [("By date", false), ("By page", true)].map(|(name, pages)| {
            choice(t(name), self.pages == pages, c).on_click(cx.listener(move |tasks, _, _, cx| {
                (tasks.pages, tasks.most) = (pages, MOST);
                cx.notify();
            }))
        });
        let show = if self.done { t("Hide completed") } else { t("Show completed") };
        let show = quiet_button("completed", show, c).h(px(34.)).px(px(12.)).on_click(cx.listener(|tasks, _, _, cx| {
            tasks.done = !tasks.done;
            cx.notify();
        }));
        div()
            .pt(px(26.))
            .pb(px(16.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(div().text_size(px(25.)).line_height(px(32.)).font_weight(FontWeight::BOLD).child(t("Tasks")))
            .child(div().flex_1().pt(px(6.)).text_color(c.low).child(tf("{} open", &[&count])))
            .child(show)
            .child(choices(c).id("sort").children(sort))
    }

    fn field(&self, today: Date, c: &Colors, cx: &mut Context<Self>) -> Div {
        let text = self.input.read(cx).value();
        let plan = speak(&text, vibenote_core::now().datetime()).1;
        let signs = [plan.due.map(Sign::Due), plan.bell.map(|bell| Sign::Clock(bell.time()))];
        div()
            .h(px(44.))
            .px(px(12.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.line)
            .bg(c.bg)
            .child(icon("plus", 16., c.low))
            .child(div().flex_1().min_w_0().child(Input::new(&self.input).appearance(false).bordered(false).focus_bordered(false)))
            .children(signs.into_iter().flatten().map(|sign| chip(sign, false, today, c)))
    }
}

impl Render for Tasks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (c, today) = (colors(cx), vibenote_core::now().date());
        let groups = self.groups(today, cx);
        let open = groups.iter().flat_map(|group| &group.rows).filter(|row| !row.done).count();
        let all: usize = groups.iter().map(|group| group.rows.len()).sum();
        let mut list = div().flex().flex_col();
        let mut index = 0;
        for group in &groups {
            if index >= self.most {
                break;
            }
            let color = if group.late { c.danger } else { c.text };
            let ask = group.page.clone();
            list = list.child(
                div()
                    .id(("group", index))
                    .pt(px(20.))
                    .pb(px(5.))
                    .pl(px(12.))
                    .flex()
                    .gap(px(8.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(color).child(group.title.clone()))
                    .child(div().text_color(c.low).child(group.rows.len().to_string()))
                    .when_some(ask, |title, path| {
                        title.cursor_pointer().on_click(cx.listener(move |_, _, _, cx| cx.emit(Ask::Open(path.clone(), false))))
                    }),
            );
            for row in group.rows.iter().take(self.most - index) {
                list = list.child(self.row(row, index, today, &c, cx));
                index += 1;
            }
        }
        if all > self.most {
            let more = quiet_button("more", tf("{} more", &[&(all - self.most)]), &c).mt(px(12.));
            list = list.child(more.on_click(cx.listener(|tasks, _, _, cx| {
                tasks.most += MOST;
                cx.notify();
            })));
        }
        let hint = t("Every line with a box in your notes shows up here. Right-click a line to give it a date and a reminder.");
        let body = div()
            .w_full()
            .max_w(px(WIDE))
            .px(px(32.))
            .pb(px(40.))
            .child(self.head(open, &c, cx))
            .child(self.field(today, &c, cx))
            .child(list)
            .when(all == 0, |body| body.child(div().pt(px(28.)).text_color(c.mid).line_height(px(21.)).child(hint)));
        div().id("tasks").size_full().overflow_y_scroll().flex().flex_col().items_center().child(body)
    }
}
