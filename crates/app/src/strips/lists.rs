use super::{COLOR, DIAGRAM, FORMAT, FORMS, Item, PENS, SPLIT, SPREAD, STYLE};
use vibenote_lang::t;

pub const LEFT: &[Item] = &[("app.side", true), ("go.back", true), ("go.on", true)];
pub const NEAR: &[Item] = &[("page.new", true), ("page.folder", false), ("page.random", false)];
pub const RIGHT: &[Item] = &[
    ("app.commands", false),
    ("app.search", false),
    ("app.open", true),
    ("app.graph", true),
    ("app.tasks", true),
    ("cards.learn", true),
    ("app.look", false),
    ("view.present", false),
    ("view.full", false),
    ("app.import", false),
    ("app.trash", false),
    ("app.settings", true),
];

pub const TEXT: &[Item] = &[
    (STYLE, true),
    ("text.plain", false),
    ("text.h1", false),
    ("text.h2", false),
    ("text.h3", false),
    ("text.h4", false),
    (SPLIT, true),
    ("text.bold", true),
    ("text.italic", true),
    ("text.under", true),
    ("text.strike", true),
    ("text.color", true),
    ("text.marker", true),
    ("text.raise", true),
    ("text.lower", true),
    ("text.code", true),
    ("text.math", false),
    ("text.link", true),
    ("text.clear", true),
    (SPLIT, true),
    ("text.align.left", true),
    ("text.align.center", true),
    ("text.align.right", true),
    (SPLIT, true),
    ("text.list", true),
    ("text.numbers", true),
    ("text.task", true),
    ("text.quote", true),
    ("text.comment", false),
    (SPLIT, true),
    ("text.up", false),
    ("text.down", false),
];

pub const DRAW: &[Item] = &[
    ("tool.point", true),
    (SPLIT, true),
    (PENS, true),
    (SPLIT, true),
    ("tool.rub", true),
    ("tool.lasso", true),
    ("pick.read", true),
    (FORMS, true),
    ("tool.line", false),
    ("tool.arrow", false),
    ("tool.rect", false),
    ("tool.ellipse", false),
    ("tool.triangle", false),
    ("tool.hand", true),
    ("tool.finger", false),
];

pub const INSERT: &[Item] = &[
    ("insert.file", true),
    (SPLIT, true),
    ("insert.table", true),
    ("insert.sheet", true),
    ("insert.chart", true),
    (DIAGRAM, true),
    ("insert.math", true),
    ("insert.code", true),
    ("insert.callout", true),
    ("insert.fold", true),
    ("insert.card", true),
    ("task.date", true),
    (SPREAD, true),
    ("insert.contents", true),
    ("insert.line", true),
    (SPLIT, true),
    ("text.link", true),
    ("insert.date", true),
    ("insert.time", true),
    ("page.template", true),
];

pub const VIEW: &[Item] = &[
    ("view.present", true),
    ("view.present.here", false),
    ("view.full", true),
    ("view.twin", true),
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
    ("page.print", true),
    ("page.html", false),
    ("page.markdown", false),
    ("page.reveal", false),
    ("pick.unlock", false),
];

pub const REVIEW: &[Item] = &[
    ("spell.on", true),
    ("spell.language", true),
    ("spell.next", true),
    ("spell.last", true),
    (SPLIT, true),
    ("text.find", true),
    ("text.replace", true),
    (SPLIT, true),
    ("page.history", true),
    (SPLIT, true),
    ("app.tasks", true),
    ("cards.learn", true),
    ("cards.page", false),
];

pub const TABLE: &[Item] = &[
    ("table.row.above", true),
    ("table.row.below", true),
    ("table.row.delete", true),
    (SPLIT, true),
    ("table.column.left", true),
    ("table.column.right", true),
    ("table.column.delete", true),
    (SPLIT, true),
    ("table.align.left", true),
    ("table.align.center", true),
    ("table.align.right", true),
    (SPLIT, true),
    (FORMAT, true),
    (COLOR, true),
    (SPLIT, true),
    ("table.sort.up", true),
    ("table.sort.down", true),
    ("table.total", true),
    ("table.fill", true),
    ("table.chart", true),
    (SPLIT, true),
    ("table.advance", true),
    ("table.simple", true),
    ("table.delete", true),
];

const LABELS: &[(&str, &str)] = &[
    ("insert.file", "File"),
    ("insert.table", "Table"),
    ("insert.sheet", "Advanced table"),
    ("insert.chart", "Chart"),
    (DIAGRAM, "Diagram"),
    ("insert.math", "Formula"),
    ("insert.code", "Code"),
    ("insert.callout", "Note box"),
    ("insert.line", "Divider"),
    ("insert.fold", "Section"),
    ("insert.card", "Flashcard"),
    ("cards.learn", "Learn"),
    ("cards.page", "Learn this page"),
    ("insert.contents", "Contents"),
    (SPREAD, "Columns"),
    ("insert.date", "Date"),
    ("insert.time", "Time"),
    ("page.template", "Template"),
    ("view.present", "Present"),
    ("view.present.here", "From here"),
    ("view.full", "Full screen"),
    ("view.twin", "Side by side"),
    ("view.reset", "100 %"),
    ("view.fit", "Show everything"),
    ("paper.plain", "Blank"),
    ("paper.dots", "Dotted"),
    ("paper.grid", "Squared"),
    ("paper.lines", "Lined"),
    ("page.print", "Print and PDF"),
    ("page.html", "HTML"),
    ("page.markdown", "Markdown"),
    ("tool.point", "Select"),
    ("tool.rub", "Eraser"),
    ("tool.lasso", "Lasso"),
    ("pick.read", "To text"),
    ("tool.hand", "Move"),
    (FORMS, "Shapes"),
    ("spell.on", "Spelling"),
    ("spell.next", "Next mistake"),
    ("spell.last", "Previous"),
    ("spell.language", "Language"),
    ("text.find", "Find"),
    ("text.replace", "Replace"),
    ("page.history", "Versions"),
    (FORMAT, "Format"),
    (COLOR, "Color"),
    ("table.total", "Total"),
    ("table.fill", "Fill down"),
    ("table.chart", "Chart"),
    ("table.advance", "Advanced table"),
    ("table.simple", "Simple table"),
];

pub fn label(strip: &str, id: &str) -> Option<&'static str> {
    if strip == "insert" && id == "text.link" {
        return Some(t("Link"));
    }
    LABELS.iter().find(|(own, _)| *own == id).map(|(_, text)| t(text)).filter(|_| strip != "text")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_translated() {
        assert!(LABELS.iter().all(|(_, text)| vibenote_lang::known(text)));
        assert_eq!(label("text", "insert.table"), None);
    }
}
