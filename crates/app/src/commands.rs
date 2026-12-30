use gpui::Keystroke;
use std::collections::BTreeMap;
use vibenote_lang::t;

pub struct Command {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub keys: &'static str,
}

const fn c(id: &'static str, title: &'static str, icon: &'static str, keys: &'static str) -> Command {
    Command { id, title, icon, keys }
}

pub const COMMANDS: &[Command] = &[
    c("app.commands", "All commands", "keyboard", "ctrl-p"),
    c("app.open", "Open page", "search", "ctrl-o"),
    c("app.search", "Search the notebook", "search", "ctrl-shift-f"),
    c("app.settings", "Settings", "gear", "ctrl-,"),
    c("app.side", "Show or hide the sidebar", "side", "ctrl-shift-e"),
    c("app.graph", "Graph of all pages", "graph", "ctrl-g"),
    c("app.tasks", "All tasks", "checks", "f3"),
    c("cards.learn", "Learn flashcards", "cards", "f4"),
    c("cards.page", "Learn the flashcards of this page", "cards", ""),
    c("app.import", "Import from Obsidian or OneNote", "import", ""),
    c("app.trash", "Trash", "trash", ""),
    c("book.share", "Share this notebook", "people", ""),
    c("app.sync", "Sync and account", "cloud", ""),
    c("app.update", "Check for updates", "sync", ""),
    c("app.restart", "Restart VibeNote", "sync", ""),
    c("app.book", "Switch notebook", "book", ""),
    c("app.look", "Switch between light and dark", "moon", ""),
    c("page.new", "New page", "plus", "ctrl-n"),
    c("page.sub", "New subpage", "right", "ctrl-shift-n"),
    c("page.folder", "New section", "folderplus", ""),
    c("page.template", "Insert template", "template", ""),
    c("page.rename", "Rename page", "rename", "f2"),
    c("page.twin", "Duplicate page", "copy", ""),
    c("page.star", "Add or remove bookmark", "star", "ctrl-shift-s"),
    c("page.history", "Show versions", "history", ""),
    c("page.free", "Turn into a Markdown file", "sync", ""),
    c("book.convert", "Turn all old pages into Markdown files", "sync", ""),
    c("page.markdown", "Copy as Markdown", "copy", ""),
    c("page.print", "Print or save as PDF", "print", "ctrl-shift-p"),
    c("page.html", "Export as HTML", "download", ""),
    c("page.link", "Copy link to page", "link", ""),
    c("page.reveal", "Show in Explorer", "folder", ""),
    c("page.random", "Random page", "dice", ""),
    c("page.delete", "Move page to trash", "trash", ""),
    c("tab.close", "Close tab", "x", "ctrl-w"),
    c("tab.back", "Reopen closed tab", "undo", "ctrl-shift-t"),
    c("tab.next", "Next tab", "right", "ctrl-tab"),
    c("tab.last", "Previous tab", "left", "ctrl-shift-tab"),
    c("go.back", "Back", "back", "alt-left"),
    c("go.on", "Forward", "on", "alt-right"),
    c("go.link", "Follow link at the cursor", "link", "ctrl-enter"),
    c("edit.undo", "Undo", "undo", "ctrl-z"),
    c("edit.redo", "Redo", "redo", "ctrl-y"),
    c("edit.cut", "Cut", "copy", "ctrl-x"),
    c("edit.copy", "Copy", "copy", "ctrl-c"),
    c("edit.paste", "Paste", "text", "ctrl-v"),
    c("edit.paste.plain", "Paste as plain text", "text", "ctrl-shift-v"),
    c("edit.all", "Select all", "select", "ctrl-a"),
    c("edit.twin", "Duplicate selection", "copy", "ctrl-shift-d"),
    c("edit.delete", "Delete selection", "trash", ""),
    c("text.find", "Find on this page", "search", "ctrl-f"),
    c("text.replace", "Replace on this page", "rename", "ctrl-h"),
    c("spell.on", "Check the spelling", "spell", ""),
    c("spell.next", "Next mistake", "down", "f7"),
    c("spell.last", "Previous mistake", "up", "shift-f7"),
    c("spell.language", "Language of the page", "language", ""),
    c("text.plain", "Normal text", "text", "ctrl-0"),
    c("text.h1", "Heading 1", "heading", "ctrl-1"),
    c("text.h2", "Heading 2", "heading", "ctrl-2"),
    c("text.h3", "Heading 3", "heading", "ctrl-3"),
    c("text.h4", "Heading 4", "heading", "ctrl-4"),
    c("text.bold", "Bold", "bold", "ctrl-b"),
    c("text.italic", "Italic", "italic", "ctrl-i"),
    c("text.under", "Underlined", "under", "ctrl-u"),
    c("text.strike", "Strikethrough", "strike", "ctrl-shift-x"),
    c("text.marker", "Highlighted", "marker", "ctrl-shift-h"),
    c("text.color", "Text color", "ink", "ctrl-shift-u"),
    c("text.raise", "Superscript", "raise", "ctrl-."),
    c("text.lower", "Subscript", "lower", "ctrl-alt-."),
    c("text.code", "Inline code", "code", "ctrl-e"),
    c("text.math", "Inline formula", "formula", "ctrl-m"),
    c("text.link", "Link a page", "link", "ctrl-k"),
    c("text.clear", "Clear formatting", "clear", "ctrl-shift-space"),
    c("text.list", "List", "list", "ctrl-shift-8"),
    c("text.numbers", "Numbered list", "numbers", "ctrl-shift-7"),
    c("text.task", "Task", "task", "ctrl-shift-9"),
    c("text.quote", "Quote", "quote", "ctrl-shift-."),
    c("text.align.left", "Align left", "align-l", "ctrl-shift-l"),
    c("text.align.center", "Center", "align-c", "ctrl-shift-c"),
    c("text.align.right", "Align right", "align-r", "ctrl-shift-r"),
    c("text.comment", "Comment, hidden when presenting", "note", "ctrl-/"),
    c("text.up", "Move line up", "up", ""),
    c("text.down", "Move line down", "down", ""),
    c("insert.file", "Insert picture, PDF or file", "clip", "ctrl-shift-o"),
    c("file.open", "Open the file", "arrow", ""),
    c("file.reveal", "Show the file in Explorer", "folder", ""),
    c("file.switch", "Switch between preview and attachment", "eye", ""),
    c("file.remove", "Remove from the page", "trash", ""),
    c("insert.table", "Insert table", "table", ""),
    c("insert.sheet", "Insert advanced table", "sheet", ""),
    c("insert.chart", "Insert chart", "chart", ""),
    c("diagram.flow", "Flowchart", "diagram", ""),
    c("diagram.sequence", "Sequence diagram", "diagram", ""),
    c("diagram.mind", "Mind map", "diagram", ""),
    c("diagram.time", "Timeline", "diagram", ""),
    c("diagram.plan", "Schedule", "diagram", ""),
    c("diagram.state", "State diagram", "diagram", ""),
    c("diagram.class", "Class diagram", "diagram", ""),
    c("insert.code", "Insert code block", "codebox", ""),
    c("insert.math", "Insert formula block", "formula", ""),
    c("insert.line", "Insert divider", "line", ""),
    c("insert.callout", "Insert note box", "info", ""),
    c("task.date", "Due date and reminder", "bell", "ctrl-shift-a"),
    c("insert.card", "Insert flashcard", "cards", ""),
    c("insert.fold", "Insert foldable section", "fold", ""),
    c("insert.contents", "Insert table of contents", "contents", ""),
    c("columns.two", "Two columns", "split", ""),
    c("columns.three", "Three columns", "split", ""),
    c("columns.four", "Four columns", "split", ""),
    c("columns.off", "Remove columns", "x", ""),
    c("insert.date", "Insert date", "calendar", "alt-shift-d"),
    c("insert.time", "Insert time", "clock", "alt-shift-t"),
    c("table.row.above", "Table: row above", "row-above", ""),
    c("table.row.below", "Table: row below", "row-below", ""),
    c("table.row.delete", "Table: delete row", "row-less", ""),
    c("table.column.left", "Table: column to the left", "column-left", ""),
    c("table.column.right", "Table: column to the right", "column-right", ""),
    c("table.column.delete", "Table: delete column", "column-less", ""),
    c("table.align.left", "Table: align column left", "align-l", ""),
    c("table.align.center", "Table: center column", "align-c", ""),
    c("table.align.right", "Table: align column right", "align-r", ""),
    c("table.sort.up", "Table: sort ascending", "sortup", ""),
    c("table.sort.down", "Table: sort descending", "sortdown", ""),
    c("table.total", "Table: add the total of the column", "sum", ""),
    c("table.fill", "Table: fill down", "filldown", ""),
    c("table.chart", "Chart from this table", "chart", ""),
    c("chart.edit", "Change the chart", "gear", ""),
    c("chart.text", "Edit the chart as text", "code", ""),
    c("chart.delete", "Delete chart", "trash", ""),
    c("table.advance", "Turn into an advanced table", "sheet", ""),
    c("table.simple", "Turn into a simple table", "table", ""),
    c("table.delete", "Delete table", "trash", ""),
    c("tool.point", "Tool: text and selection", "text", "alt-1"),
    c("tool.pen", "Tool: pen", "pen", "alt-2"),
    c("tool.rub", "Tool: eraser", "eraser", "alt-3"),
    c("tool.lasso", "Tool: lasso", "lasso", "alt-4"),
    c("tool.hand", "Tool: hand", "hand", "alt-5"),
    c("tool.finger", "Draw with the finger", "finger", ""),
    c("tool.line", "Shape: line", "line", "alt-6"),
    c("tool.arrow", "Shape: arrow", "arrow", "alt-7"),
    c("tool.rect", "Shape: rectangle", "rect", "alt-8"),
    c("tool.ellipse", "Shape: ellipse", "circle", "alt-9"),
    c("tool.triangle", "Shape: triangle", "triangle", ""),
    c("guide.ruler", "Ruler", "ruler", ""),
    c("guide.square", "Set square", "setsquare", ""),
    c("pick.front", "Bring selection to front", "front", ""),
    c("pick.back", "Send selection to back", "behind", ""),
    c("pick.lock", "Lock selection", "lock", ""),
    c("sound.record", "Start or stop a recording", "mic", ""),
    c("sound.pause", "Pause or continue the recording", "pause", ""),
    c("sound.here", "Play from here", "play", ""),
    c("pick.read", "Turn handwriting into text", "reads", ""),
    c("pick.read.copy", "Copy handwriting as text", "reads", ""),
    c("pick.unlock", "Unlock everything", "unlock", ""),
    c("paper.plain", "Paper: blank", "page", ""),
    c("paper.dots", "Paper: dotted", "dots", ""),
    c("paper.grid", "Paper: squared", "paper", ""),
    c("paper.lines", "Paper: lined", "ruled", ""),
    c("view.in", "Zoom in", "zoom-in", "ctrl-+"),
    c("view.out", "Zoom out", "zoom-out", "ctrl--"),
    c("view.reset", "Zoom to 100 %", "zoom", "ctrl-alt-0"),
    c("view.fit", "Show everything", "fit", "ctrl-shift-0"),
    c("view.present", "Present", "present", "f5"),
    c("view.present.here", "Present from here", "present", "shift-f5"),
    c("view.twin", "Two pages side by side", "twin", "f8"),
    c("view.other", "Go to the page beside", "right", "f6"),
    c("view.full", "Full screen", "max", "f11"),
    c("view.tools", "Show or hide the tools", "up", "ctrl-f1"),
];

impl Command {
    pub fn name(&self) -> &'static str {
        t(self.title)
    }
}

pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.id == id)
}

pub fn keys_of(command: &Command, own: &BTreeMap<String, String>) -> String {
    own.get(command.id).cloned().unwrap_or_else(|| command.keys.into())
}

pub fn pressed(stroke: &Keystroke) -> String {
    let held = stroke.modifiers;
    let mut out = String::new();
    for (on, name) in [(held.control, "ctrl-"), (held.alt, "alt-"), (held.shift, "shift-"), (held.platform, "win-")] {
        if on {
            out.push_str(name);
        }
    }
    let key = match stroke.key.as_str() {
        "=" if held.control && !held.shift => "+",
        key => key,
    };
    out + key
}

pub fn match_keys(stroke: &Keystroke, own: &BTreeMap<String, String>) -> Option<&'static str> {
    let name = pressed(stroke);
    COMMANDS.iter().find(|command| keys_of(command, own) == name).map(|command| command.id)
}

pub fn spell(keys: &str) -> String {
    if keys.is_empty() {
        return String::new();
    }
    let (held, last) = match keys.strip_suffix("--") {
        Some(front) => (front.split('-').collect::<Vec<_>>(), "-"),
        None => {
            let mut parts: Vec<&str> = keys.split('-').collect();
            let last = parts.pop().unwrap_or_default();
            (parts, last)
        }
    };
    let mut out = String::new();
    for part in held {
        out += match part {
            "ctrl" => t("Ctrl "),
            "alt" => t("Alt "),
            "shift" => t("Shift "),
            _ => "Win ",
        };
    }
    out + &match last {
        "tab" => "Tab".into(),
        "enter" => t("Enter").into(),
        "space" => t("Space").into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "delete" => t("Del").into(),
        other => other.to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_used_once() {
        let mut seen = std::collections::HashSet::new();
        for command in COMMANDS {
            assert!(command.keys.is_empty() || seen.insert(command.keys), "{}", command.keys);
            assert!(vibenote_lang::known(command.title), "{}", command.title);
            assert!(crate::assets::ICONS.iter().any(|(name, _)| *name == format!("icons/{}.svg", command.icon)), "{}", command.icon);
        }
    }

    #[test]
    fn spells_keys_for_people() {
        assert_eq!(spell("ctrl--"), "Ctrl -");
        assert_eq!(spell("ctrl-shift-tab"), "Ctrl Shift Tab");
        assert_eq!(spell("f2"), "F2");
    }
}
