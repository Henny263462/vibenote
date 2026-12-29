use super::{Vault, join, title};
use crate::files;
use crate::model::{FolderMeta, GROUP, LAYOUT, PageRef, SECTION};
use crate::names::{hidden, natural};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    Folder,
    Board,
    Doc,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub path: String,
    pub name: String,
    pub form: Form,
    pub level: u8,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub children: Vec<Node>,
    pub files: Vec<String>,
}

impl Node {
    pub fn find(&self, path: &str) -> Option<&Node> {
        if self.path == path {
            return Some(self);
        }
        self.children.iter().find_map(|child| {
            let near = child.path == path || path.strip_prefix(child.path.as_str()).is_some_and(|rest| rest.starts_with('/'));
            near.then(|| child.find(path)).flatten()
        })
    }

    pub fn pages(&self) -> Vec<&Node> {
        let mut found = Vec::new();
        self.walk(&mut |node| {
            if node.form != Form::Folder {
                found.push(node);
            }
        });
        found
    }

    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Node)) {
        visit(self);
        self.children.iter().for_each(|child| child.walk(visit));
    }
}

pub(super) fn meta(folder: &Path) -> Option<FolderMeta> {
    [SECTION, GROUP].iter().map(|name| folder.join(name)).find(|path| path.exists()).map(|path| files::read_json(&path).unwrap_or_default())
}

impl Vault {
    pub fn tree(&self) -> Node {
        let book = self.book();
        let mut root = Node { name: self.name(), ..blank(String::new()) };
        self.fill(&mut root, &book.order, &book.pages);
        root
    }

    fn fill(&self, node: &mut Node, order: &[String], refs: &[PageRef]) -> bool {
        let (mut folders, mut pages, mut others) = (Vec::new(), Vec::new(), false);
        let Ok(entries) = std::fs::read_dir(self.at(&node.path)) else { return false };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if hidden(&name) {
                continue;
            }
            let path = join(&node.path, &name);
            if entry.file_type().is_ok_and(|kind| kind.is_file()) {
                if name.ends_with(".md") && path != "AGENTS.md" {
                    pages.push(Node { name: title(&path).into(), form: Form::Doc, ..blank(path) });
                } else {
                    others = true;
                    node.files.push(path);
                }
            } else if entry.path().join(LAYOUT).is_file() {
                pages.push(Node { form: Form::Board, ..blank(path) });
            } else {
                let mut child = blank(path);
                let meta = meta(&entry.path());
                let known = meta.is_some();
                let meta = meta.unwrap_or_default();
                (child.color, child.icon) = (meta.color.clone(), meta.icon.clone());
                let only_files = self.fill(&mut child, &meta.order, &meta.pages);
                node.files.append(&mut child.files);
                if known || !only_files {
                    folders.push(child);
                } else {
                    others = true;
                }
            }
        }
        let place = |name: &str, list: &[String]| list.iter().position(|known| known == name).unwrap_or(usize::MAX);
        folders.sort_by(|a, b| place(&a.name, order).cmp(&place(&b.name, order)).then_with(|| natural(&a.name, &b.name)));
        let known: Vec<String> = refs.iter().map(|page| page.dir.clone()).collect();
        let file = |node: &Node| super::split(&node.path).1.to_string();
        pages.sort_by(|a, b| place(&file(a), &known).cmp(&place(&file(b), &known)).then_with(|| natural(&a.name, &b.name)));
        let mut deepest = 0;
        for page in &mut pages {
            let wanted = refs.iter().find(|known| known.dir == file(page)).map_or(0, |known| known.level);
            page.level = wanted.min(deepest);
            deepest = (page.level + 1).min(super::order::DEEPEST);
        }
        let empty = folders.is_empty() && pages.is_empty();
        node.children = folders;
        node.children.append(&mut pages);
        empty && others
    }
}

pub fn blank(path: String) -> Node {
    let name = super::split(&path).1.to_string();
    Node { path, name, form: Form::Folder, level: 0, color: None, icon: None, children: Vec::new(), files: Vec::new() }
}
