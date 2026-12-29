use crate::files;
use crate::markdown::{Block, Target, lines, pieces, plain};
use crate::model::{Kind, LAYOUT, Layout};
use crate::page::{doc::read, take, thing};
use crate::vault::{Form, Node, Vault};
use std::path::Path;
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub src: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Todo {
    pub src: String,
    pub offset: usize,
    pub done: bool,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    pub src: String,
    pub offset: usize,
    pub level: u8,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mention {
    pub path: String,
    pub title: String,
    pub line: String,
    pub linked: bool,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub path: String,
    pub title: String,
    pub form: Form,
    pub parts: Vec<Part>,
    pub plain: String,
    pub links: Vec<String>,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub todos: Vec<Todo>,
    pub titles: Vec<Title>,
    pub changed: Option<SystemTime>,
    pub(super) stamp: u64,
}

fn seen(path: &Path) -> (u64, Option<SystemTime>) {
    let Ok(info) = std::fs::metadata(path) else { return (0, None) };
    let when = info.modified().ok();
    let nanos = when.and_then(|when| when.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |since| since.as_nanos() as u64);
    (nanos.rotate_left(7) ^ info.len(), when)
}

pub(super) fn stamp(vault: &Vault, page: &Node) -> u64 {
    let place = vault.at(&page.path);
    if page.form == Form::Doc {
        return seen(&place).0;
    }
    let files = std::fs::read_dir(&place).into_iter().flatten().flatten().map(|entry| entry.path());
    files.filter(|path| !path.to_string_lossy().ends_with(crate::model::INK)).fold(0, |sum, path| sum ^ seen(&path).0)
}

impl Note {
    pub(super) fn read(vault: &Vault, page: &Node, stamp: u64) -> Self {
        let place = vault.at(&page.path);
        let mut changed = seen(&place).1;
        let parts = if page.form == Form::Doc {
            leaves(&files::read_text(&place).unwrap_or_default())
        } else {
            changed = seen(&place.join(LAYOUT)).1;
            texts(&place)
        };
        Self { changed, ..Self::new(&page.path, &page.name, page.form, parts, stamp) }
    }

    pub fn new(path: &str, title: &str, form: Form, parts: Vec<Part>, stamp: u64) -> Self {
        let mut note = Self {
            path: path.into(),
            title: title.into(),
            form,
            plain: parts.iter().map(|part| plain(&part.text)).collect::<Vec<_>>().join("\n"),
            parts,
            links: Vec::new(),
            tags: Vec::new(),
            aliases: Vec::new(),
            todos: Vec::new(),
            titles: Vec::new(),
            changed: None,
            stamp,
        };
        note.learn();
        note
    }

    fn learn(&mut self) {
        for part in &self.parts {
            let mut list = "";
            for line in lines(&part.text) {
                let content = &part.text[line.content..line.range.end];
                let shown = || pieces(content).iter().filter(|piece| !piece.mark).map(|piece| &content[piece.range.clone()]).collect::<String>();
                match line.block {
                    Block::Front => {
                        list = front(content, list, &mut self.tags, &mut self.aliases);
                        continue;
                    }
                    Block::Code | Block::Fence { .. } | Block::Math | Block::MathFence | Block::TableRule => continue,
                    Block::Heading(level) => self.titles.push(Title { src: part.src.clone(), offset: line.content, level, text: shown() }),
                    Block::Task { state, .. } => {
                        self.todos.push(Todo { src: part.src.clone(), offset: line.content, done: state != ' ', text: shown() });
                    }
                    _ => {}
                }
                for piece in pieces(content) {
                    match piece.target {
                        Some(Target::Page(page) | Target::Embed(page)) if !piece.mark => self.links.push(page),
                        Some(Target::Tag(tag)) if !self.tags.contains(&tag) => self.tags.push(tag),
                        _ => {}
                    }
                }
            }
        }
    }
}

fn front<'a>(line: &'a str, list: &'a str, tags: &mut Vec<String>, aliases: &mut Vec<String>) -> &'a str {
    let (key, values) = match line.split_once(':') {
        Some((key, values)) if !line.starts_with([' ', '-']) => (key.trim(), values),
        _ => (list, line.trim().strip_prefix("- ").unwrap_or_default()),
    };
    let into = match key {
        "tags" | "tag" => tags,
        "aliases" | "alias" => aliases,
        _ => return "",
    };
    let bare = values.trim().trim_start_matches('[').trim_end_matches(']');
    let words = bare.split(',').map(|word| word.trim().trim_matches(['"', '\'', '#'])).filter(|word| !word.is_empty());
    into.extend(words.map(String::from));
    key
}

fn leaves(text: &str) -> Vec<Part> {
    let (_, body) = take(text);
    let doc = read(&body);
    let mut parts = vec![Part { src: String::new(), text: doc.main }];
    parts.extend(doc.boxes.into_iter().filter(|(_, text)| thing(text).is_none()).map(|(tag, text)| Part { src: tag.id, text }));
    parts
}

fn texts(place: &Path) -> Vec<Part> {
    let layout: Layout = files::read_json(&place.join(LAYOUT)).unwrap_or_default();
    let mut items: Vec<_> = layout.items.iter().filter(|item| item.kind == Kind::Text).collect();
    items.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut names: Vec<String> = items.iter().map(|item| item.src.clone()).collect();
    let others = std::fs::read_dir(place).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    names.extend(others.filter(|name| name.ends_with(".md") && !name.starts_with('.') && !items.iter().any(|item| item.src == *name)));
    names.into_iter().filter_map(|src| Some(Part { text: files::read_text(&place.join(&src)).ok()?, src })).collect()
}
