use super::{Board, Place};
use gpui::Context;
use vibenote_core::index::fuzzy;
use vibenote_core::text::Look;
use vibenote_lang::t;

const MOST: usize = 9;

#[derive(Clone, Debug)]
pub enum Act {
    Put(String),
    Look(Look),
    Block(&'static str, usize),
    Run(&'static str),
}

#[derive(Clone, Debug)]
pub struct Hint {
    pub icon: &'static str,
    pub title: String,
    pub note: String,
    pub act: Act,
}

pub struct Suggest {
    pub from: usize,
    pub list: Vec<Hint>,
    pub at: usize,
}

const SLASH: &[(&str, &str, &str, Act)] = &[
    ("heading", "Heading 1", "title titel h1", Act::Look(Look::Heading(1))),
    ("heading", "Heading 2", "title titel h2", Act::Look(Look::Heading(2))),
    ("heading", "Heading 3", "title titel h3", Act::Look(Look::Heading(3))),
    ("list", "List", "bullets punkte", Act::Look(Look::Bullet)),
    ("numbers", "Numbered list", "numbers zahlen", Act::Look(Look::Number)),
    ("task", "Task", "todo checkbox", Act::Look(Look::Task)),
    ("quote", "Quote", "cite zitat", Act::Look(Look::Quote)),
    ("table", "Table", "grid raster", Act::Block("|  |  |  |\n| --- | --- | --- |\n|  |  |  |\n|  |  |  |", 2)),
    ("sheet", "Advanced table", "excel sheet formula calc tabelle rechnen", Act::Block(super::run::SHEET, 2)),
    ("chart", "Chart", "diagram graph plot diagramm säulen balken kreis linie", Act::Run("insert.chart")),
    ("diagram", "Flowchart", "flow ablauf mermaid diagram diagramm", Act::Run("diagram.flow")),
    ("diagram", "Sequence diagram", "mermaid diagram diagramm ablauf", Act::Run("diagram.sequence")),
    ("diagram", "Mind map", "mindmap mermaid diagram diagramm", Act::Run("diagram.mind")),
    ("diagram", "Timeline", "timeline mermaid zeitleiste diagram diagramm", Act::Run("diagram.time")),
    ("diagram", "Schedule", "gantt mermaid plan diagram diagramm", Act::Run("diagram.plan")),
    ("codebox", "Code block", "source quelltext", Act::Block("```\n\n```", 4)),
    ("formula", "Formula", "math latex equation mathe gleichung", Act::Run("insert.math")),
    ("line", "Divider", "rule line linie strich", Act::Block("---\n", 4)),
    ("info", "Note box", "callout note info notiz", Act::Block("> [!info] ", 10)),
    ("fold", "Foldable section", "toggle fold collapse aufklappen einklappen klappbar abschnitt", Act::Run("insert.fold")),
    ("bell", "Due date and reminder", "termin fällig datum erinnerung wecker aufgabe due date reminder deadline task", Act::Run("task.date")),
    ("cards", "Flashcard", "karteikarte lernen quiz question frage anki vokabel", Act::Run("insert.card")),
    ("split", "Two columns", "columns spalten nebeneinander", Act::Run("columns.two")),
    ("split", "Three columns", "columns spalten nebeneinander", Act::Run("columns.three")),
    ("contents", "Table of contents", "toc outline headings inhaltsverzeichnis gliederung", Act::Run("insert.contents")),
    ("bulb", "Tip", "callout hint", Act::Block("> [!tip] ", 9)),
    ("warn", "Warning", "callout caution achtung warnung", Act::Block("> [!warning] ", 13)),
    ("help", "Question", "callout help hilfe", Act::Block("> [!question] ", 14)),
    ("fire", "Important", "callout wichtig", Act::Block("> [!important] ", 15)),
    ("link", "Link a page", "link wiki", Act::Put(String::new())),
    ("image", "Picture or file", "photo attachment pdf foto anhang", Act::Run("insert.file")),
    ("calendar", "Date", "today day heute tag", Act::Run("insert.date")),
    ("clock", "Time", "now clock jetzt zeit", Act::Run("insert.time")),
    ("template", "Template", "pattern muster", Act::Run("page.template")),
];

impl Board {
    pub(super) fn look_up(&mut self, cx: &mut Context<Self>) {
        self.suggest = self.find_hints(cx).filter(|suggest| !suggest.list.is_empty());
    }

    fn find_hints(&self, cx: &Context<Self>) -> Option<Suggest> {
        let edit = self.edit.as_ref().filter(|edit| edit.place != Place::Title)?;
        let (buffer, head) = (&edit.buffer, edit.buffer.head);
        let line = buffer.line(head);
        let before = &buffer.text[line.start..head];
        if let Some(open) = before.rfind("[[").filter(|open| !before[*open..].contains("]]")) {
            let query = &before[open + 2..];
            return (!query.contains('|')).then(|| Suggest { from: line.start + open + 2, list: self.page_hints(query, cx), at: 0 });
        }
        if let Some(found) = super::cells::functions(buffer) {
            return Some(found);
        }
        let word = before.rfind(char::is_whitespace).map_or(0, |at| at + before[at..].chars().next().map_or(1, char::len_utf8));
        let part = &before[word..];
        if let Some(query) = part.strip_prefix('#').filter(|query| !query.is_empty() && !query.starts_with('#')) {
            let tags = self.book.read(cx).index.tags();
            let mut found: Vec<_> =
                tags.into_iter().filter(|(tag, _)| tag != query).filter_map(|(tag, count)| Some((fuzzy(query, &tag)?.0, tag, count))).collect();
            found.sort_by_key(|(score, _, count)| std::cmp::Reverse((*score, *count)));
            let list = found.into_iter().take(MOST).map(|(_, tag, count)| Hint {
                icon: "hash",
                title: tag.clone(),
                note: count.to_string(),
                act: Act::Put(format!("{tag} ")),
            });
            return Some(Suggest { from: line.start + word + 1, list: list.collect(), at: 0 });
        }
        let query = part.strip_prefix('/').filter(|query| query.chars().all(char::is_alphanumeric))?;
        let mut found: Vec<_> = SLASH
            .iter()
            .enumerate()
            .filter_map(|(index, hint)| {
                let title = fuzzy(query, t(hint.1)).map(|found| found.0 + 20);
                Some((title.or_else(|| fuzzy(query, hint.2).map(|found| found.0))?, index, hint))
            })
            .collect();
        if !query.is_empty() {
            found.sort_by_key(|(score, index, _)| (std::cmp::Reverse(*score), *index));
        }
        let list = found.into_iter().take(MOST + 3).map(|(_, _, (icon, title, _, act))| Hint {
            icon,
            title: t(title).into(),
            note: String::new(),
            act: act.clone(),
        });
        Some(Suggest { from: line.start + word, list: list.collect(), at: 0 })
    }

    fn page_hints(&self, query: &str, cx: &Context<Self>) -> Vec<Hint> {
        let index = &self.book.read(cx).index;
        let mut found: Vec<(i64, Hint)> = Vec::new();
        for note in index.notes.values().filter(|note| note.path != self.page.path) {
            let names = std::iter::once(&note.title).chain(&note.aliases);
            let Some(score) = names.filter_map(|name| fuzzy(query, name)).map(|found| found.0).max() else { continue };
            let folder = vibenote_core::vault::split(&note.path).0.to_string();
            let hint = Hint { icon: "page", title: note.title.clone(), note: folder, act: Act::Put(format!("{}]]", index.name_for(&note.path))) };
            found.push((score, hint));
        }
        found.sort_by_key(|(score, hint)| (std::cmp::Reverse(*score), hint.title.len()));
        let known = found.iter().any(|(_, hint)| hint.title.to_lowercase() == query.trim().to_lowercase());
        let mut list: Vec<Hint> = found.into_iter().take(MOST).map(|(_, hint)| hint).collect();
        if !known && !query.trim().is_empty() {
            list.push(Hint { icon: "plus", title: query.trim().into(), note: t("new page").into(), act: Act::Put(format!("{}]]", query.trim())) });
        }
        list
    }

    pub fn accept(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(suggest) = self.suggest.take() else { return };
        let Some(hint) = suggest.list.get(index).cloned() else { return };
        let from = suggest.from;
        let clear = |buffer: &mut vibenote_core::text::Buffer| {
            let head = buffer.head;
            buffer.replace(from..head, "");
        };
        match hint.act {
            Act::Put(text) if text.is_empty() => {
                self.alter(false, cx, |buffer| {
                    clear(buffer);
                    buffer.insert("[[");
                });
                return self.look_up(cx);
            }
            Act::Put(text) => self.alter(false, cx, |buffer| {
                let mut head = buffer.head;
                if text.ends_with("]]") && buffer.text[head..].starts_with("]]") {
                    head += 2;
                }
                buffer.replace(from..head, &text);
            }),
            Act::Look(look) => self.alter(false, cx, |buffer| {
                clear(buffer);
                buffer.set_look(look);
            }),
            Act::Block(text, cursor) => self.alter(false, cx, |buffer| {
                clear(buffer);
                buffer.put_block(text, cursor);
            }),
            Act::Run(id) => {
                self.alter(false, cx, clear);
                cx.emit(super::Said::Run(id));
            }
        }
        self.suggest = None;
    }
}
