use gpui::Keystroke;
use std::collections::BTreeMap;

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
    c("app.commands", "Alle Befehle", "keyboard", "ctrl-p"),
    c("app.open", "Seite öffnen", "search", "ctrl-o"),
    c("app.search", "Im Notizbuch suchen", "search", "ctrl-shift-f"),
    c("app.settings", "Einstellungen", "gear", "ctrl-,"),
    c("app.side", "Seitenleiste ein- oder ausblenden", "side", "ctrl-shift-e"),
    c("app.panel", "Infoleiste ein- oder ausblenden", "panel", "ctrl-shift-i"),
    c("app.graph", "Netz aller Seiten", "graph", "ctrl-g"),
    c("app.import", "Aus Obsidian oder OneNote importieren", "import", ""),
    c("app.trash", "Papierkorb", "trash", ""),
    c("app.update", "Nach Updates suchen", "sync", ""),
    c("app.restart", "VibeNote neu starten", "sync", ""),
    c("app.book", "Notizbuch wechseln", "book", ""),
    c("app.look", "Hell oder dunkel wechseln", "moon", ""),
    c("page.new", "Neue Seite", "plus", "ctrl-n"),
    c("page.sub", "Neue Unterseite", "right", "ctrl-shift-n"),
    c("page.folder", "Neuer Abschnitt", "folderplus", ""),
    c("page.today", "Tagesnotiz öffnen", "calendar", "ctrl-d"),
    c("page.template", "Vorlage einfügen", "template", ""),
    c("page.rename", "Seite umbenennen", "rename", "f2"),
    c("page.twin", "Seite duplizieren", "copy", ""),
    c("page.star", "Lesezeichen setzen oder entfernen", "star", "ctrl-shift-s"),
    c("page.history", "Versionen ansehen", "history", ""),
    c("page.free", "Freie Seite daraus machen", "draw", ""),
    c("page.markdown", "Als Markdown kopieren", "copy", ""),
    c("page.html", "Als HTML exportieren", "download", ""),
    c("page.link", "Link zur Seite kopieren", "link", ""),
    c("page.reveal", "Im Explorer zeigen", "folder", ""),
    c("page.random", "Zufällige Seite", "dice", ""),
    c("page.delete", "Seite in den Papierkorb", "trash", ""),
    c("tab.close", "Tab schließen", "x", "ctrl-w"),
    c("tab.back", "Geschlossenen Tab wieder öffnen", "undo", "ctrl-shift-t"),
    c("tab.next", "Nächster Tab", "right", "ctrl-tab"),
    c("tab.last", "Vorheriger Tab", "left", "ctrl-shift-tab"),
    c("go.back", "Zurück", "back", "alt-left"),
    c("go.on", "Vorwärts", "on", "alt-right"),
    c("go.link", "Link unter dem Cursor folgen", "link", "ctrl-enter"),
    c("edit.undo", "Rückgängig", "undo", "ctrl-z"),
    c("edit.redo", "Wiederholen", "redo", "ctrl-y"),
    c("edit.cut", "Ausschneiden", "copy", "ctrl-x"),
    c("edit.copy", "Kopieren", "copy", "ctrl-c"),
    c("edit.paste", "Einfügen", "text", "ctrl-v"),
    c("edit.paste.plain", "Als reinen Text einfügen", "text", "ctrl-shift-v"),
    c("edit.all", "Alles auswählen", "select", "ctrl-a"),
    c("edit.twin", "Auswahl verdoppeln", "copy", "ctrl-shift-d"),
    c("edit.delete", "Auswahl löschen", "trash", ""),
    c("text.find", "Auf dieser Seite suchen", "search", "ctrl-f"),
    c("text.replace", "Auf dieser Seite ersetzen", "rename", "ctrl-h"),
    c("text.plain", "Normaler Text", "text", "ctrl-0"),
    c("text.h1", "Überschrift 1", "heading", "ctrl-1"),
    c("text.h2", "Überschrift 2", "heading", "ctrl-2"),
    c("text.h3", "Überschrift 3", "heading", "ctrl-3"),
    c("text.h4", "Überschrift 4", "heading", "ctrl-4"),
    c("text.bold", "Fett", "bold", "ctrl-b"),
    c("text.italic", "Kursiv", "italic", "ctrl-i"),
    c("text.under", "Unterstrichen", "under", "ctrl-u"),
    c("text.strike", "Durchgestrichen", "strike", "ctrl-shift-x"),
    c("text.marker", "Markiert", "marker", "ctrl-shift-h"),
    c("text.code", "Code im Text", "code", "ctrl-e"),
    c("text.math", "Formel im Text", "formula", "ctrl-m"),
    c("text.link", "Seite verlinken", "link", "ctrl-k"),
    c("text.clear", "Formatierung entfernen", "clear", "ctrl-shift-space"),
    c("text.list", "Liste", "list", "ctrl-shift-8"),
    c("text.numbers", "Nummerierte Liste", "numbers", "ctrl-shift-7"),
    c("text.task", "Aufgabe", "task", "ctrl-shift-9"),
    c("text.quote", "Zitat", "quote", "ctrl-shift-."),
    c("text.up", "Zeile nach oben", "up", ""),
    c("text.down", "Zeile nach unten", "down", ""),
    c("insert.file", "Bild, PDF oder Datei einfügen", "clip", "ctrl-shift-o"),
    c("insert.table", "Tabelle einfügen", "table", ""),
    c("insert.code", "Codeblock einfügen", "codebox", ""),
    c("insert.math", "Formelblock einfügen", "formula", ""),
    c("insert.line", "Trennlinie einfügen", "line", ""),
    c("insert.callout", "Hinweisbox einfügen", "info", ""),
    c("insert.date", "Datum einfügen", "calendar", "alt-shift-d"),
    c("insert.time", "Uhrzeit einfügen", "clock", "alt-shift-t"),
    c("table.row.above", "Tabelle: Zeile darüber", "rows", ""),
    c("table.row.below", "Tabelle: Zeile darunter", "rows", ""),
    c("table.row.delete", "Tabelle: Zeile löschen", "rows", ""),
    c("table.column.left", "Tabelle: Spalte links", "columns", ""),
    c("table.column.right", "Tabelle: Spalte rechts", "columns", ""),
    c("table.column.delete", "Tabelle: Spalte löschen", "columns", ""),
    c("table.align.left", "Tabelle: Spalte linksbündig", "text", ""),
    c("table.align.center", "Tabelle: Spalte zentriert", "align-c", ""),
    c("table.align.right", "Tabelle: Spalte rechtsbündig", "text", ""),
    c("table.delete", "Tabelle löschen", "trash", ""),
    c("tool.point", "Werkzeug: Text und Auswahl", "text", "alt-1"),
    c("tool.pen", "Werkzeug: Stift", "pen", "alt-2"),
    c("tool.rub", "Werkzeug: Radierer", "eraser", "alt-3"),
    c("tool.lasso", "Werkzeug: Lasso", "lasso", "alt-4"),
    c("tool.hand", "Werkzeug: Hand", "hand", "alt-5"),
    c("tool.line", "Form: Linie", "line", "alt-6"),
    c("tool.arrow", "Form: Pfeil", "arrow", "alt-7"),
    c("tool.rect", "Form: Rechteck", "rect", "alt-8"),
    c("tool.ellipse", "Form: Ellipse", "circle", "alt-9"),
    c("tool.triangle", "Form: Dreieck", "triangle", ""),
    c("pick.front", "Auswahl nach vorn", "front", ""),
    c("pick.back", "Auswahl nach hinten", "behind", ""),
    c("pick.lock", "Auswahl sperren", "lock", ""),
    c("pick.unlock", "Alles entsperren", "unlock", ""),
    c("paper.plain", "Papier: leer", "page", ""),
    c("paper.dots", "Papier: gepunktet", "dots", ""),
    c("paper.grid", "Papier: kariert", "paper", ""),
    c("paper.lines", "Papier: liniert", "ruled", ""),
    c("view.in", "Vergrößern", "zoom", "ctrl-+"),
    c("view.out", "Verkleinern", "zoom", "ctrl--"),
    c("view.reset", "Zoom auf 100 %", "zoom", "ctrl-alt-0"),
    c("view.fit", "Alles zeigen", "fit", "ctrl-shift-0"),
];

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
            "ctrl" => "Strg ",
            "alt" => "Alt ",
            "shift" => "Umschalt ",
            _ => "Win ",
        };
    }
    out + &match last {
        "tab" => "Tab".into(),
        "enter" => "Eingabe".into(),
        "space" => "Leertaste".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "delete" => "Entf".into(),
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
            assert!(crate::assets::ICONS.iter().any(|(name, _)| *name == format!("icons/{}.svg", command.icon)), "{}", command.icon);
        }
    }

    #[test]
    fn spells_keys_for_people() {
        assert_eq!(spell("ctrl--"), "Strg -");
        assert_eq!(spell("ctrl-shift-tab"), "Strg Umschalt Tab");
        assert_eq!(spell("f2"), "F2");
    }
}
