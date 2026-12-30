mod arrange;
mod attach;
mod bars;
mod canvas;
mod cells;
mod chartcard;
mod charts;
mod clip;
mod edit;
pub mod find;
mod fit;
mod guide;
mod handles;
mod hover;
mod insert;
mod keep;
mod keys;
mod live;
mod maker;
mod mixer;
mod mouse;
mod paint;
mod paints;
mod pen;
mod pens;
mod pick;
mod quill;
mod reads;
mod run;
mod screen;
mod show;
mod signs;
mod sounds;
mod spelling;
mod stage;
mod strip;
mod strokes;
mod styles;
mod suggest;
mod tabs;
mod touch;
mod typing;
mod undo;
mod view;

pub use arrange::{Job, Kit, compose};
pub use attach::{How, launch};
pub use edit::{Edit, Place};
pub use mouse::Drag;
pub use paints::{GLOWS, INKS, glow_of, ink_of};
pub use pick::Picked;
pub use reads::lines_of;
pub use spelling::Fixes;
pub use strokes::shade;
pub use suggest::Suggest;
pub use view::View;

use crate::book::{Book, Told, book};
use crate::pictures::Pictures;
use crate::sheet::{Shapes, Sheet};
use crate::speller::speller;
use crate::strips::Mode;
use gpui::{App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Point, SharedString, Subscription, Task, Window};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vibenote_core::markdown::Target;
use vibenote_core::model::Shape;
use vibenote_core::page::Page;
use vibenote_core::vault::{Form, Vault};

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
    Here,
    Follow(Target, bool),
    When(String, usize, vibenote_core::tasks::Plan),
    Run(&'static str),
    Rename(String),
    Menu(Point<Pixels>),
    Choose(Vec<PathBuf>, Option<vibenote_core::ink::Spot>),
    More(Point<Pixels>),
    Strip(Point<Pixels>, &'static str),
    Style(Point<Pixels>, &'static str),
    Rest(Point<Pixels>, Vec<&'static str>),
    Problem(String),
    Note(String),
}

pub struct Laid {
    key: u64,
    pub sheet: Rc<Sheet>,
    pub high: f32,
    pub wide: f32,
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
    last: Mode,
    pub edit: Option<Edit>,
    pub picked: Picked,
    pub drag: Option<Drag>,
    pub suggest: Option<Suggest>,
    pub pop: Option<strip::Pop>,
    mix: Option<[f32; 3]>,
    held: Option<mixer::Track>,
    pub maker: Option<maker::Maker>,
    pub charter: Option<charts::Charter>,
    pub charted: Option<(String, usize)>,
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
    counted: std::cell::Cell<(u64, usize)>,
    glance: Option<(String, usize)>,
    turned: BTreeMap<String, usize>,
    pub charts: std::cell::RefCell<HashMap<(String, usize), crate::chart::Live>>,
    pub aimed: Option<attach::Aimed>,
    pub find: Option<find::Find>,
    pub show: Option<show::Show>,
    pub fixes: Option<Fixes>,
    slips: HashMap<String, spelling::Seen>,
    settle: bool,
    pulse: Option<Task<()>>,
    saving: Option<Task<()>>,
    holding: Option<Task<()>>,
    heard: Option<sounds::Heard>,
    pub live: Option<live::Live>,
    others: live::Others,
    tries: u8,
    visible: bool,
    dirty: bool,
    warned: Option<Instant>,
    keyed: bool,
    guide: Option<vibenote_core::ink::guide::Guide>,
    _beat: Task<()>,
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
            cx.observe(&speller(cx), |_, _, cx| cx.notify()),
            cx.observe(&crate::deck::deck(cx), |board, _, cx| board.listen(cx)),
            cx.subscribe(&book, |board, _, told: &Told, cx| board.hear(told, cx)),
            cx.subscribe(&crate::cloud::cloud(cx), |board, _, heard: &crate::cloud::Heard, cx| board.told(&heard.0, cx)),
            cx.on_release(|board, cx| board.bid(cx)),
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
            last: Mode::Text,
            edit: None,
            picked: Picked::default(),
            drag: None,
            suggest: None,
            pop: None,
            mix: None,
            held: None,
            maker: None,
            charter: None,
            charted: None,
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
            counted: Default::default(),
            glance: None,
            turned: BTreeMap::new(),
            charts: Default::default(),
            aimed: None,
            heard: None,
            live: None,
            others: live::Others::default(),
            tries: 0,
            visible: false,
            dirty: false,
            warned: None,
            keyed: false,
            guide: None,
            find: None,
            show: None,
            fixes: None,
            slips: HashMap::new(),
            settle: false,
            pulse: None,
            saving: None,
            holding: None,
            _beat: Self::pulse_live(cx),
            _watch: watch,
        }
    }

    pub fn title(&self) -> SharedString {
        self.page.layout.title.clone().into()
    }

    pub fn is_doc(&self) -> bool {
        self.page.form == Form::Doc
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
