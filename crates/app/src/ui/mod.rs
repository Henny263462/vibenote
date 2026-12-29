mod acts;
mod context;
pub mod graph;
mod history;
mod import;
mod life;
mod looks;
mod make;
mod menu;
mod over;
mod palette;
mod settings;
mod shortcuts;
mod side;
mod tabs;
mod trash;
mod tree;
mod updates;
mod welcome;
pub mod widgets;
pub mod window;

const UPDATES: usize = 2;

#[derive(Clone, Debug)]
pub enum Ask {
    Open(String, bool),
    Run(&'static str),
    Menu(gpui::Point<gpui::Pixels>, String),
    Seek(String),
    Create(String),
    Template(String),
    Rename(String, String),
    Place(String, String, Option<String>),
    Focus,
    Close,
}
