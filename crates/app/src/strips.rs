use crate::commands::find;
use crate::saved::Saved;
use vibenote_lang::t;

pub type Item = (&'static str, bool);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Text,
    Draw,
    Insert,
    View,
}

pub const TITLE: &str = "title";
pub const PENS: &str = "draw.pens";
pub const FORMS: &str = "draw.forms";
pub const SPLIT: &str = "";

pub const LEFT: &[Item] = &[("app.side", true), ("go.back", true), ("go.on", true)];
pub const NEAR: &[Item] = &[("page.new", true), ("page.folder", false), ("page.random", false)];
pub const RIGHT: &[Item] = &[
    ("app.commands", false),
    ("app.search", false),
    ("app.open", true),
    ("app.graph", true),
    ("app.look", false),
    ("view.present", false),
    ("view.full", false),
    ("app.import", false),
    ("app.trash", false),
    ("app.settings", true),
];

const TEXT: &[Item] = &[
    ("text.plain", false),
    ("text.h1", true),
    ("text.h2", true),
    ("text.h3", true),
    ("text.h4", false),
    (SPLIT, true),
    ("text.bold", true),
    ("text.italic", true),
    ("text.under", true),
    ("text.strike", true),
    ("text.marker", true),
    ("text.code", true),
    ("text.math", false),
    ("text.link", true),
    ("text.clear", true),
    (SPLIT, true),
    ("text.list", true),
    ("text.numbers", true),
    ("text.task", true),
    ("text.quote", true),
    (SPLIT, true),
    ("text.up", false),
    ("text.down", false),
    ("text.find", false),
    ("text.replace", false),
];

const DRAW: &[Item] = &[
    ("tool.point", true),
    (SPLIT, true),
    (PENS, true),
    (SPLIT, true),
    ("tool.rub", true),
    ("tool.lasso", true),
    (FORMS, true),
    ("tool.line", false),
    ("tool.arrow", false),
    ("tool.rect", false),
    ("tool.ellipse", false),
    ("tool.triangle", false),
    ("tool.hand", true),
    ("tool.finger", false),
];

const INSERT: &[Item] = &[
    ("insert.file", true),
    (SPLIT, true),
    ("insert.table", true),
    ("insert.sheet", true),
    ("insert.chart", true),
    ("insert.math", true),
    ("insert.code", true),
    ("insert.callout", true),
    ("insert.line", true),
    (SPLIT, true),
    ("text.link", true),
    ("insert.date", true),
    ("insert.time", true),
    ("page.template", true),
];

const VIEW: &[Item] = &[
    ("view.present", true),
    ("view.present.here", false),
    ("view.full", true),
    (SPLIT, true),
    ("view.out", true),
    ("view.in", true),
    ("view.reset", true),
    ("view.fit", true),
    (SPLIT, true),
    ("paper.plain", true),
    ("paper.dots", true),
    ("paper.grid", true),
    ("paper.lines", true),
    (SPLIT, true),
    ("page.history", true),
    ("page.html", false),
    ("page.markdown", false),
    ("page.reveal", false),
    ("pick.unlock", false),
];

impl Mode {
    pub const ALL: [Self; 4] = [Self::Text, Self::Draw, Self::Insert, Self::View];

    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Draw => "draw",
            Self::Insert => "insert",
            Self::View => "view",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Draw => "pen",
            Self::Insert => "plus",
            Self::View => "eye",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Text => t("Text"),
            Self::Draw => t("Draw"),
            Self::Insert => t("Insert"),
            Self::View => t("View"),
        }
    }
}

pub fn items(strip: &str) -> Vec<Item> {
    let own = match strip {
        TITLE => return [LEFT, NEAR, RIGHT].join(&(SPLIT, true)),
        "draw" => DRAW,
        "insert" => INSERT,
        "view" => VIEW,
        _ => TEXT,
    };
    own.to_vec()
}

pub fn face(id: &str) -> (&'static str, &'static str) {
    match id {
        PENS => ("pen", t("Pens")),
        FORMS => ("shapes", t("Shapes")),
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
        for strip in ["text", "draw", "insert", "view", TITLE] {
            assert!(items(strip).iter().all(|(id, _)| *id == SPLIT || !face(id).1.is_empty()), "{strip}");
        }
    }

    #[test]
    fn flips_and_resets() {
        let mut saved = Saved::default();
        let count = visible(&saved, "text", TEXT).len();
        flip(&mut saved, "text", "text.h4");
        flip(&mut saved, "text", "text.h1");
        flip(&mut saved, "text", "text.h2");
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
