mod crowd;
mod graph;
mod note;
mod relink;
mod resolve;
mod search;

pub use graph::{Dot, Graph};
pub use note::{Mention, Note, Part, Title, Todo};
pub use relink::{follow, relink};
pub use search::{Hit, fuzzy};

use crate::vault::{Node, Vault, split};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct Index {
    pub notes: BTreeMap<String, Arc<Note>>,
    names: HashMap<String, Vec<Arc<Note>>>,
    files: HashMap<String, Vec<String>>,
}

impl Index {
    pub fn build(vault: &Vault, tree: &Node, old: &Index) -> Self {
        let notes = tree.pages().into_iter().map(|page| {
            let stamp = note::stamp(vault, page);
            let known = old.notes.get(&page.path).filter(|note| note.stamp == stamp && note.form == page.form);
            (page.path.clone(), known.cloned().unwrap_or_else(|| Arc::new(Note::read(vault, page, stamp))))
        });
        let notes: BTreeMap<String, Arc<Note>> = notes.collect();
        let mut names: HashMap<String, Vec<Arc<Note>>> = HashMap::with_capacity(notes.len());
        for note in notes.values() {
            let mut keys = vec![split(resolve::path_of(note)).1.to_lowercase()];
            keys.extend(note.aliases.iter().map(|alias| alias.to_lowercase()));
            keys.sort_unstable();
            keys.dedup();
            keys.into_iter().for_each(|key| names.entry(key).or_default().push(note.clone()));
        }
        let mut files: HashMap<String, Vec<String>> = HashMap::new();
        for file in &tree.files {
            files.entry(split(file).1.to_lowercase()).or_default().push(file.clone());
        }
        Self { notes, names, files }
    }

    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for tag in self.notes.values().flat_map(|note| &note.tags) {
            counts.entry(tag.to_lowercase()).or_insert_with(|| (tag.clone(), 0)).1 += 1;
        }
        let mut tags: Vec<(String, usize)> = counts.into_values().collect();
        tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| crate::names::natural(&a.0, &b.0)));
        tags
    }

    pub fn todos(&self) -> Vec<(&Arc<Note>, &Todo)> {
        self.notes.values().flat_map(|note| note.todos.iter().map(move |todo| (note, todo))).collect()
    }
}

#[cfg(test)]
mod tests;
