mod acts;
mod context;
pub mod graph;
mod history;
mod import;
mod life;
mod make;
mod menu;
mod over;
mod palette;
mod panel;
mod settings;
mod side;
mod tabs;
mod trash;
mod tree;
mod welcome;
pub mod widgets;
pub mod window;

#[derive(Clone, Debug)]
pub enum Ask {
    Open(String, bool),
    Go(String, String, usize),
    Run(&'static str),
    Menu(gpui::Point<gpui::Pixels>, String),
    Seek(String),
    Create(String),
    Tick(String, String, usize),
    Template(String),
    Rename(String, String),
    Place(String, String, Option<String>),
    Focus,
    Close,
}
