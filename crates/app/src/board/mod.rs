mod arrange;
mod bars;
mod canvas;
mod clip;
mod edit;
pub mod find;
mod handles;
mod hover;
mod insert;
mod keys;
mod mouse;
mod paint;
mod pen;
mod pens;
mod pick;
mod run;
mod strip;
mod strokes;
mod suggest;
mod touch;
mod typing;
mod undo;
mod view;

pub use edit::{Edit, Place};
pub use mouse::Drag;
pub use pick::Picked;
pub use suggest::Suggest;
pub use view::View;

use crate::book::{Book, Told, book};
use crate::pictures::Pictures;
use crate::sheet::{Shapes, Sheet};
use crate::strips::Mode;
use gpui::{App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Point, SharedString, Subscription, Task, TaskExt, Window};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use vibenote_core::markdown::Target;
use vibenote_core::model::Shape;
use vibenote_core::page::Page;
use vibenote_core::vault::{Form, Vault};
use vibenote_lang::tf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Point,
    Pen,
    Rub,
    Lasso,
    Form(Shape),
    Hand,
}

pub enum Said {
    Follow(Target, bool),
    Run(&'static str),
    Rename(String),
    Menu(Point<Pixels>),
    More(Point<Pixels>),
    Strip(Point<Pixels>, &'static str),
    Problem(String),
    Note(String),
}

pub struct Laid {
    key: u64,
    pub sheet: Rc<Sheet>,
    pub high: f32,
}

pub struct Board {
    pub book: Entity<Book>,
    pub vault: Arc<Vault>,
    pub page: Page,
    pub focus: FocusHandle,
    pub view: View,
    pub area: Bounds<Pixels>,
    pub tool: Tool,
    pub mode: Mode,
    pub edit: Option<Edit>,
    pub picked: Picked,
    pub drag: Option<Drag>,
    pub suggest: Option<Suggest>,
    pub pop: Option<strip::Pop>,
    pub over: hover::Over,
    pub sheets: HashMap<String, Laid>,
    pub inks: strokes::Inks,
    shapes: Shapes,
    pictures: Pictures,
    past: undo::Past,
    mouse: Point<Pixels>,
    inside: bool,
    touch: touch::Touch,
    space: bool,
    lit: bool,
    reveal: bool,
    ready: bool,
    aim: Option<(String, usize)>,
    glance: Option<(String, usize)>,
    pub find: Option<find::Find>,
    pulse: Option<Task<()>>,
    saving: Option<Task<()>>,
    holding: Option<Task<()>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Said> for Board {}

impl Focusable for Board {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Board {
    pub fn new(vault: Arc<Vault>, page: Page, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (focus, book) = (cx.focus_handle(), book(cx));
        let watch = vec![
            cx.observe(&book, |_, _, cx| cx.notify()),
            cx.subscribe(&book, |board, _, told: &Told, cx| board.hear(told, cx)),
            cx.on_focus(&focus, window, |board, _, cx| board.beat(cx)),
            cx.on_blur(&focus, window, |board, _, cx| {
                board.pulse = None;
                board.suggest = None;
                board.finish_title(cx);
                board.save(cx);
                cx.notify();
            }),
        ];
        Self {
            book,
            vault,
            page,
            focus,
            view: View::default(),
            area: Bounds::default(),
            tool: Tool::Point,
            mode: Mode::Text,
            edit: None,
            picked: Picked::default(),
            drag: None,
            suggest: None,
            pop: None,
            over: hover::Over::Nothing,
            sheets: HashMap::new(),
            inks: strokes::Inks::default(),
            shapes: Shapes::default(),
            pictures: Pictures::default(),
            past: undo::Past::default(),
            mouse: Point::default(),
            inside: false,
            touch: touch::Touch::default(),
            space: false,
            lit: true,
            reveal: false,
            ready: false,
            aim: None,
            glance: None,
            find: None,
            pulse: None,
            saving: None,
            holding: None,
            _watch: watch,
        }
    }

    pub fn title(&self) -> SharedString {
        self.page.layout.title.clone().into()
    }

    pub fn is_doc(&self) -> bool {
        self.page.form == Form::Doc
    }

    fn hear(&mut self, told: &Told, cx: &mut Context<Self>) {
        match told {
            Told::Moved(moved) => {
                if let Some(new) = crate::book::went(&self.page.path, moved) {
                    self.page.path = new;
                    self.page.layout.title = vibenote_core::vault::title(&self.page.path).into();
                    self.refresh(cx);
                    cx.notify();
                }
            }
            Told::Touched(paths) => {
                let mine = |path: &String| *path == self.page.path || path.strip_prefix(&self.page.path).is_some_and(|rest| rest.starts_with('/'));
                if paths.iter().any(mine) {
                    self.refresh(cx);
                }
            }
            Told::Opened | Told::Gone(_) | Told::Problem(_) | Told::Brought => {}
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let (vault, path, known) = (self.vault.clone(), self.page.path.clone(), self.page.mark());
        let work = cx.background_executor().spawn(async move { Page::load(&vault, &path) });
        cx.spawn(async move |this, cx| {
            let Ok(new) = work.await else { return };
            let _ = this.update(cx, |board, cx| if board.page.mark() == known { board.adopt(new, cx) } else { board.refresh(cx) });
        })
        .detach();
    }

    fn adopt(&mut self, new: Page, cx: &mut Context<Self>) {
        let page = &self.page;
        let same = new.texts == page.texts && new.layout.items == page.layout.items && new.layout.background == page.layout.background;
        if new.path != page.path || page.is_changed() || self.drag.is_some() {
            return;
        }
        if same && new.strokes == page.strokes {
            self.page = new;
            return;
        }
        self.keep_past(false);
        self.page = new;
        self.after_swap();
        cx.notify();
    }

    fn after_swap(&mut self) {
        let page = &self.page;
        self.picked.items.retain(|id| page.item(id).is_some());
        self.picked.strokes.retain(|id| page.strokes.iter().any(|stroke| stroke.id == *id));
        self.edit = self.edit.take().and_then(|mut edit| {
            if let Place::Item(id) = &edit.place {
                let text = page.text(page.item(id)?)?;
                if **text != *edit.buffer.text {
                    edit.buffer.text = text.to_string();
                    edit.buffer.anchor = edit.buffer.near(edit.buffer.anchor);
                    edit.buffer.head = edit.buffer.near(edit.buffer.head);
                    edit.marked = None;
                }
            }
            Some(edit)
        });
    }

    pub fn touch(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.saving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(700)).await;
            let _ = this.update(cx, |board, cx| board.save(cx));
        }));
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        self.saving = None;
        if !self.page.is_changed() || !self.vault.at(&self.page.path).exists() {
            return;
        }
        let (page, vault) = (self.page.clone(), self.vault.clone());
        cx.background_executor().spawn(async move { page.remember(&vault) }).detach_and_log_err(cx);
        match self.page.save(&self.vault) {
            Ok(both) if both.is_empty() => {}
            Ok(both) => cx.emit(Said::Note(tf("Changed elsewhere, both versions kept: {}", &[&both.join(", ")]))),
            Err(error) => cx.emit(Said::Problem(tf("Saving failed: {}", &[&format!("{error:#}")]))),
        }
        self.book.update(cx, |book, cx| book.read(cx));
    }

    pub fn return_to(&mut self, version: &vibenote_core::page::Version, cx: &mut Context<Self>) {
        self.keep_past(false);
        match self.page.return_to(version) {
            Ok(()) => {
                self.after_swap();
                self.touch(cx);
            }
            Err(error) => cx.emit(Said::Problem(format!("{error:#}"))),
        }
    }

    fn beat(&mut self, cx: &mut Context<Self>) {
        self.lit = true;
        self.pulse = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(530)).await;
                let done = this.update(cx, |board, cx| {
                    board.lit = !board.lit;
                    if board.edit.is_some() {
                        cx.notify();
                    }
                });
                if done.is_err() {
                    return;
                }
            }
        }));
    }
}
