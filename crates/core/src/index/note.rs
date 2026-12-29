use crate::cards::{self, Card};
use crate::files;
use crate::markdown::{Block, Target, lines, pieces};
use crate::model::{Kind, LAYOUT, Layout};
use crate::page::{doc::read, moment, take, thing};
use crate::search::{Body, Has, Look, Row};
use crate::tasks::{self, Plan};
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
    pub plan: Plan,
    pub level: u8,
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
    pub body: Body,
    pub has: Vec<Has>,
    pub files: Vec<String>,
    pub created: Option<jiff::Timestamp>,
    pub links: Vec<String>,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub todos: Vec<Todo>,
    pub cards: Vec<Card>,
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
        let mut extra = Extra::default();
        let parts = if page.form == Form::Doc {
            let born = || jiff::Timestamp::try_from(std::fs::metadata(&place).ok()?.created().ok()?).ok();
            let parts = leaves(&files::read_text(&place).unwrap_or_default(), &mut extra);
            extra.created = extra.created.or_else(born);
            parts
        } else {
            changed = seen(&place.join(LAYOUT)).1;
            texts(&place, &mut extra)
        };
        let mut note = Self { changed, created: extra.created, ..Self::new(&page.path, &page.name, page.form, parts, stamp) };
        extra.has.into_iter().for_each(|has| note.holds(has));
        note.files.extend(extra.files);
        note
    }

    pub fn new(path: &str, title: &str, form: Form, parts: Vec<Part>, stamp: u64) -> Self {
        let mut note = Self {
            path: path.into(),
            title: title.into(),
            form,
            body: Body::default(),
            has: Vec::new(),
            files: Vec::new(),
            created: None,
            parts,
            links: Vec::new(),
            tags: Vec::new(),
            aliases: Vec::new(),
            todos: Vec::new(),
            cards: Vec::new(),
            titles: Vec::new(),
            changed: None,
            stamp,
        };
        note.learn();
        note
    }

    fn learn(&mut self) {
        let (mut rows, parts) = (Vec::new(), std::mem::take(&mut self.parts));
        for (place, part) in parts.iter().enumerate() {
            let mut list = "";
            for line in lines(&part.text) {
                let content = &part.text[line.content..line.range.end];
                let shown = || pieces(content).iter().filter(|piece| !piece.mark).map(|piece| &content[piece.range.clone()]).collect::<String>();
                let look = match line.block {
                    Block::Heading(_) => Look::Head,
                    Block::Task { state: ' ', .. } => Look::Open,
                    Block::Task { .. } => Look::Done,
                    _ => Look::Text,
                };
                match line.block {
                    Block::Front => {
                        list = front(content, list, &mut self.tags, &mut self.aliases);
                        continue;
                    }
                    Block::Fence { ref language } if crate::chart::is_chart(language) => {
                        self.holds(Has::Chart);
                        continue;
                    }
                    Block::Fence { .. } | Block::MathFence | Block::TableRule | Block::TableLook | Block::Rule => continue,
                    Block::Open(_) | Block::Close | Block::Gap | Block::Contents => continue,
                    Block::Code | Block::Math => {
                        self.holds(if line.block == Block::Math { Has::Formula } else { Has::Code });
                        rows.push(Row { part: place, offset: line.content, look: Look::Text, text: content.into() });
                        continue;
                    }
                    Block::Heading(level) => self.titles.push(Title { src: part.src.clone(), offset: line.content, level, text: shown() }),
                    Block::Task { state, depth } => {
                        self.todos.push(Todo {
                            src: part.src.clone(),
                            offset: line.content,
                            done: state != ' ',
                            text: tasks::clean(&shown()),
                            plan: tasks::plan_of(content),
                            level: depth,
                        });
                    }
                    _ => {}
                }
                if line.block != Block::Front {
                    let cells = matches!(line.block, Block::TableHead | Block::TableRow);
                    let text = if cells {
                        shown().split('|').map(str::trim).filter(|cell| !cell.is_empty()).collect::<Vec<_>>().join(" · ")
                    } else {
                        shown()
                    };
                    rows.push(Row { part: place, offset: line.content, look, text });
                    match line.block {
                        Block::Task { .. } => self.holds(Has::Task),
                        Block::TableHead => self.holds(Has::Table),
                        _ => {}
                    }
                }
                for piece in pieces(content) {
                    match piece.target {
                        Some(Target::Embed(page)) if !piece.mark => self.embeds(page),
                        Some(Target::Page(page)) if !piece.mark => {
                            self.holds(Has::Link);
                            self.links.push(page);
                        }
                        Some(Target::Math(_)) => self.holds(Has::Formula),
                        Some(Target::Tag(tag)) if !self.tags.contains(&tag) => self.tags.push(tag),
                        _ => {}
                    }
                }
            }
        }
        let blanks = cards::has_tag(&self.tags);
        self.cards = parts.iter().flat_map(|part| cards::find(&part.text, &part.src, blanks)).collect();
        self.parts = parts;
        self.body = Body::new(rows);
    }

    fn holds(&mut self, has: Has) {
        if !self.has.contains(&has) {
            self.has.push(has);
        }
    }

    fn embeds(&mut self, name: String) {
        if let Some((kind, src, _)) = thing(&format!("![[{name}]]")) {
            has_of(kind).into_iter().for_each(|has| self.holds(has));
            if crate::marks::is_sound(&src) {
                self.holds(Has::Sound);
            }
            self.files.push(src);
        }
        self.links.push(name);
    }

    pub fn plain(&self) -> impl Iterator<Item = &str> {
        self.body.rows.iter().map(|row| row.text.as_str())
    }
}

#[derive(Default)]
struct Extra {
    created: Option<jiff::Timestamp>,
    has: Vec<Has>,
    files: Vec<String>,
}

fn has_of(kind: Kind) -> Option<Has> {
    match kind {
        Kind::Image => Some(Has::Image),
        Kind::Pdf => Some(Has::Pdf),
        Kind::File => Some(Has::File),
        Kind::Ink => Some(Has::Ink),
        _ => None,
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

fn leaves(text: &str, extra: &mut Extra) -> Vec<Part> {
    let (front, body) = take(text);
    extra.created = front.created.as_deref().and_then(moment);
    let doc = read(&body);
    let mut parts = vec![Part { src: String::new(), text: doc.main }];
    for (tag, text) in doc.boxes {
        match thing(&text).filter(|(_, src, _)| !crate::marks::is_sound(src)) {
            Some((kind, src, _)) => {
                let kind = if tag.class.iter().any(|class| class == "ink") { Kind::Ink } else { kind };
                extra.has.extend(has_of(kind));
                extra.files.push(src);
            }
            None => parts.push(Part { src: tag.id, text }),
        }
    }
    parts
}

fn texts(place: &Path, extra: &mut Extra) -> Vec<Part> {
    let layout: Layout = files::read_json(&place.join(LAYOUT)).unwrap_or_default();
    extra.created = Some(layout.created);
    extra.has.extend(layout.items.iter().filter_map(|item| has_of(item.kind)));
    let mut items: Vec<_> = layout.items.iter().filter(|item| item.kind == Kind::Text).collect();
    items.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut names: Vec<String> = items.iter().map(|item| item.src.clone()).collect();
    let others = std::fs::read_dir(place).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    names.extend(others.filter(|name| name.ends_with(".md") && !name.starts_with('.') && !items.iter().any(|item| item.src == *name)));
    names.into_iter().filter_map(|src| Some(Part { text: files::read_text(&place.join(&src)).ok()?, src })).collect()
}
