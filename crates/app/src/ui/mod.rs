mod acts;
mod cells;
mod chores;
mod context;
mod fixes;
mod found;
pub mod graph;
mod history;
mod import;
mod learn;
mod life;
mod looks;
mod make;
mod menu;
mod month;
mod over;
mod pair;
mod palette;
mod passage;
mod picks;
pub mod press;
mod prints;
mod reminders;
mod settings;
mod shortcuts;
mod side;
mod spelling;
mod stage;
mod study;
mod sync;
mod tabs;
mod taping;
mod taskrows;
mod tasks;
mod trash;
mod tree;
mod updates;
mod welcome;
mod when;
pub mod widgets;
pub mod window;

use vibenote_core::tasks::Plan;

const SPELLING: usize = 3;
const UPDATES: usize = 5;
const SYNC: usize = 7;

#[derive(Clone, Debug, PartialEq)]
pub struct Chore {
    pub path: String,
    pub src: String,
    pub at: usize,
    pub text: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Ask {
    Tick(Chore),
    When(Chore, Plan),
    Plan(Chore, Plan),
    Task(String),
    Open(String, bool),
    Spot(String, String, usize, bool),
    File(String),
    Filters(gpui::Point<gpui::Pixels>),
    Run(&'static str),
    Menu(gpui::Point<gpui::Pixels>, String),
    Seek(String),
    Create(String),
    Template(String),
    Rename(String, String),
    Place(String, String, Option<String>),
    Say(String, bool),
    Focus,
    Close,
}

impl Ask {
    fn fresh(self, fresh: bool) -> Self {
        match self {
            Self::Open(path, _) => Self::Open(path, fresh),
            Self::Spot(path, src, offset, _) => Self::Spot(path, src, offset, fresh),
            other => other,
        }
    }
}
