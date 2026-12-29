mod acts;
mod cells;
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
mod over;
mod pair;
mod palette;
mod passage;
mod picks;
pub mod press;
mod prints;
mod settings;
mod shortcuts;
mod side;
mod spelling;
mod stage;
mod study;
mod tabs;
mod trash;
mod tree;
mod updates;
mod welcome;
pub mod widgets;
pub mod window;

const SPELLING: usize = 3;
const UPDATES: usize = 4;

#[derive(Clone, Debug)]
pub enum Ask {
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
