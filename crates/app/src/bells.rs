use crate::book::{Book, book};
use crate::renew::Renew;
use gpui::{App, AppContext, Context, Entity, Global, Subscription, Task};
use std::sync::Arc;
use std::time::Duration;
use vibenote_bell::{Bell, Home, Link, sync};
use vibenote_core::index::{Index, Note, Todo};
use vibenote_core::tasks::{Date, day_label, moment, shift};
use vibenote_lang::{many, t};

pub const ID: &str = "VibeNote";
const PAST: i64 = 3 * 86_400;
const DAYS: i64 = 21;

#[derive(Default)]
pub struct Bells {
    last: Option<(String, Vec<Bell>)>,
    index: Option<(Arc<Index>, bool, i8)>,
    work: Option<Task<()>>,
    _watch: Option<Subscription>,
}

struct Shelf(#[allow(dead_code)] Entity<Bells>);

impl Global for Shelf {}

fn one(root: &str, note: &Note, todo: &Todo, now: i64) -> Option<Bell> {
    let bell = todo.plan.bell.filter(|_| !todo.done)?;
    let at = moment(bell)?;
    let due = todo.plan.due.map(|due| format!("{}: {} · ", t("Due"), day_label(due, bell.date()))).unwrap_or_default();
    let link = Link { book: root.into(), page: note.path.clone(), src: todo.src.clone(), at: todo.offset, text: todo.text.clone() };
    (at > now - PAST).then(|| Bell { at, title: todo.text.clone(), note: format!("{due}{}", note.title), link, snooze: true })
}

fn morning(root: &str, index: &Index, day: Date, hour: i8) -> Option<Bell> {
    let mut todos = index.todos();
    todos.retain(|(_, todo)| !todo.done && todo.plan.day() == Some(day));
    todos.sort_by_key(|(_, todo)| (todo.plan.bell, -todo.plan.high));
    let names: Vec<&str> = todos.iter().take(3).map(|(_, todo)| todo.text.as_str()).collect();
    let rest = if todos.len() > names.len() { " …" } else { "" };
    let link = Link { book: root.into(), ..Link::default() };
    (!todos.is_empty()).then_some(())?;
    Some(Bell {
        at: moment(day.at(hour, 0, 0, 0))?,
        title: many(todos.len(), "1 task for today", "{} tasks for today"),
        note: format!("{}{rest}", names.join(", ")),
        link,
        snooze: false,
    })
}

fn list(root: &str, index: &Index, hour: i8) -> Vec<Bell> {
    let now = vibenote_core::now();
    let mut bells: Vec<Bell> = index.todos().into_iter().filter_map(|(note, todo)| one(root, note, todo, now.timestamp().as_second())).collect();
    if hour > 0 {
        bells.extend((0..DAYS).filter_map(|away| morning(root, index, shift(now.date(), away), hour)));
    }
    bells
}

impl Bells {
    pub fn install(cx: &mut App) {
        if std::env::var_os("VIBENOTE_DRIVE").is_some() {
            return;
        }
        let shelf = book(cx);
        let entity = cx.new(|cx| Self { _watch: Some(cx.observe(&shelf, Self::look)), ..Self::default() });
        cx.set_global(Shelf(entity));
    }

    fn look(&mut self, shelf: Entity<Book>, cx: &mut Context<Self>) {
        let shelf = shelf.read(cx);
        let Some(vault) = shelf.vault.as_ref().filter(|_| !shelf.index.notes.is_empty() || shelf.tree.pages().is_empty()) else { return };
        let (on, hour) = (shelf.saved.bells, shelf.saved.morning);
        if self.index.as_ref().is_some_and(|(index, was, then)| Arc::ptr_eq(index, &shelf.index) && (*was, *then) == (on, hour)) {
            return;
        }
        self.index = Some((shelf.index.clone(), on, hour));
        let root = vault.root.to_string_lossy().into_owned();
        let bells = if on { list(&root, &shelf.index, hour) } else { Vec::new() };
        let wish = (root, bells);
        if self.last.as_ref() == Some(&wish) {
            return;
        }
        self.last = Some(wish.clone());
        self.work = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let folder = crate::saved::folder();
            let exe = std::env::current_exe().ok().filter(|_| Renew::official());
            let work = cx.background_executor().spawn(async move { sync(&Home { id: ID, folder: &folder, exe: exe.as_deref() }, &wish.0, &wish.1) });
            if let Err(error) = work.await {
                eprintln!("{error:#}");
            }
        }));
    }
}
