mod lists;

pub use lists::{LEFT, NEAR, RIGHT, label};

use crate::commands::find;
use crate::saved::Saved;
use lists::{DRAW, INSERT, REVIEW, TABLE, TEXT, VIEW};
use vibenote_lang::t;

pub type Item = (&'static str, bool);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Text,
    Insert,
    Draw,
    Review,
    View,
    Table,
}

pub const TITLE: &str = "title";
pub const PENS: &str = "draw.pens";
pub const FORMS: &str = "draw.forms";
pub const STYLE: &str = "text.style";
pub const FORMAT: &str = "table.format";
pub const COLOR: &str = "table.color";
pub const DIAGRAM: &str = "insert.diagram";
pub const SPREAD: &str = "insert.columns";
pub const SPLIT: &str = "";

impl Mode {
    pub const ALL: [Self; 5] = [Self::Text, Self::Insert, Self::Draw, Self::Review, Self::View];

    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Draw => "draw",
            Self::Insert => "insert",
            Self::Review => "review",
            Self::View => "view",
            Self::Table => "table",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Text => t("Start"),
            Self::Draw => t("Draw"),
            Self::Insert => t("Insert"),
            Self::Review => t("Review"),
            Self::View => t("View"),
            Self::Table => t("Table"),
        }
    }
}

pub fn items(strip: &str) -> Vec<Item> {
    let own = match strip {
        TITLE => return [LEFT, NEAR, RIGHT].join(&(SPLIT, true)),
        "draw" => DRAW,
        "insert" => INSERT,
        "review" => REVIEW,
        "view" => VIEW,
        "table" => TABLE,
        _ => TEXT,
    };
    own.to_vec()
}

pub fn face(id: &str) -> (&'static str, &'static str) {
    match id {
        PENS => ("pen", t("Pens")),
        FORMS => ("shapes", t("Shapes")),
        STYLE => ("heading", t("Text style")),
        FORMAT => ("percent", t("Number format")),
        SPREAD => ("split", t("Columns")),
        DIAGRAM => ("diagram", t("Diagram")),
        COLOR => ("palette", t("Cell color")),
        _ => find(id).map_or(("", ""), |command| (command.icon, command.name())),
    }
}

fn name(strip: &str, id: &str) -> String {
    format!("{strip}/{id}")
}

pub fn shown(saved: &Saved, strip: &str, item: &Item) -> bool {
    item.1 != saved.flipped.contains(&name(strip, item.0))
}

pub fn visible(saved: &Saved, strip: &str, items: &[Item]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for item in items {
        let double = item.0 == SPLIT && out.last().is_none_or(|last| *last == SPLIT);
        if !double && shown(saved, strip, item) {
            out.push(item.0);
        }
    }
    while out.last() == Some(&SPLIT) {
        out.pop();
    }
    out
}

pub fn flip(saved: &mut Saved, strip: &str, id: &str) {
    let name = name(strip, id);
    if !saved.flipped.remove(&name) {
        saved.flipped.insert(name);
    }
}

pub fn reset(saved: &mut Saved, strip: &str) {
    let front = name(strip, "");
    saved.flipped.retain(|name| !name.starts_with(&front));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_a_face() {
        for strip in ["text", "draw", "insert", "review", "view", "table", TITLE] {
            assert!(items(strip).iter().all(|(id, _)| *id == SPLIT || !face(id).1.is_empty()), "{strip}");
        }
    }

    #[test]
    fn flips_and_resets() {
        let mut saved = Saved::default();
        let count = visible(&saved, "text", TEXT).len();
        flip(&mut saved, "text", "text.math");
        flip(&mut saved, "text", "text.bold");
        flip(&mut saved, "text", "text.link");
        assert_eq!(visible(&saved, "text", TEXT).len(), count - 1);
        reset(&mut saved, "text");
        assert_eq!(saved, Saved::default());
    }

    #[test]
    fn leaves_no_lonely_split() {
        let saved = Saved::default();
        assert_ne!(visible(&saved, "text", TEXT).last(), Some(&SPLIT));
        assert_eq!(visible(&saved, "x", &[(SPLIT, true), (SPLIT, true)]), Vec::<&str>::new());
    }
}
