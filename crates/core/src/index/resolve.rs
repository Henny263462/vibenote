use super::{Index, Mention, Note};
use crate::names::decoded;
use crate::page::Page;
use crate::vault::{Vault, split};
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn bare(target: &str) -> &str {
    let target = target.split('#').next().unwrap_or_default().trim();
    target.strip_suffix(".md").unwrap_or(target).trim_start_matches("../").trim_start_matches("./").trim_matches('/')
}

pub(super) fn path_of(note: &Note) -> &str {
    note.path.strip_suffix(".md").unwrap_or(&note.path)
}

impl Index {
    pub fn resolve(&self, target: &str, from: &str) -> Option<&Arc<Note>> {
        let wanted = bare(target).to_lowercase();
        if wanted.is_empty() {
            return target.starts_with('#').then(|| self.notes.get(from)).flatten();
        }
        let tail = format!("/{wanted}");
        let home = split(from).0;
        let score = |note: &Note| {
            let path = path_of(note).to_lowercase();
            let near = (split(&note.path).0 == home) as u8;
            if path == wanted {
                Some(6 + near)
            } else if path.ends_with(&tail) {
                Some(4 + near)
            } else {
                note.aliases.iter().any(|alias| alias.to_lowercase() == wanted).then_some(2 + near)
            }
        };
        let last = split(&wanted).1;
        let whole = if last == wanted { None } else { self.names.get(&wanted) };
        let near = self.names.get(last).into_iter().chain(whole).flatten();
        let found = near.filter_map(|note| Some((score(note)?, note)));
        found.min_by_key(|(score, note)| (u8::MAX - score, note.path.len())).map(|(_, note)| note)
    }

    pub fn asset(&self, vault: &Vault, page: &Page, name: &str) -> PathBuf {
        let place = page.asset(vault, name);
        if place.exists() {
            return place;
        }
        let name = decoded(name);
        let place = page.asset(vault, &name);
        if place.exists() {
            return place;
        }
        self.file(&name, &page.path).map_or(place, |file| vault.at(file))
    }

    pub fn file(&self, name: &str, from: &str) -> Option<&str> {
        let wanted = name.replace('\\', "/").to_lowercase();
        let wanted = wanted.trim().trim_start_matches("../").trim_start_matches("./").trim_matches('/');
        let tail = format!("/{wanted}");
        let fits = |file: &&String| file.to_lowercase() == wanted || file.to_lowercase().ends_with(&tail);
        let home = split(from).0;
        let shared = |file: &str| file.split('/').zip(home.split('/')).take_while(|(a, b)| a == b).count();
        let found = self.files.get(split(wanted).1)?.iter().filter(fits);
        found.min_by_key(|file| (usize::MAX - shared(file), file.len())).map(String::as_str)
    }

    pub fn home(&self, file: &str) -> Option<String> {
        let name = split(file).1.to_lowercase();
        let holds = |note: &&Arc<Note>| {
            let inside = file.strip_prefix(note.path.as_str()).is_some_and(|rest| rest.starts_with('/'));
            let mut names = note.files.iter().chain(&note.links).filter(|link| split(&link.to_lowercase()).1 == name);
            inside || names.any(|link| self.file(link, &note.path) == Some(file))
        };
        self.notes.values().find(holds).map(|note| note.path.clone())
    }

    pub fn file_names(&self) -> impl Iterator<Item = &String> {
        self.files.values().flatten()
    }

    pub fn name_for(&self, path: &str) -> String {
        let Some(note) = self.notes.get(path) else { return crate::vault::title(path).into() };
        let single = self.names.get(&note.title.to_lowercase()).is_none_or(|same| same.len() < 2);
        if single { note.title.clone() } else { path_of(note).into() }
    }

    pub fn mentions(&self, path: &str) -> Vec<Mention> {
        let Some(me) = self.notes.get(path) else { return Vec::new() };
        let title = me.title.to_lowercase();
        let mut found = Vec::new();
        for note in self.notes.values().filter(|note| note.path != path) {
            let mention = |line: &str, linked| Mention { path: note.path.clone(), title: note.title.clone(), line: line.trim().into(), linked };
            let points = |link: &&String| self.resolve(link, &note.path).is_some_and(|found| found.path == path);
            let links: Vec<&String> = note.links.iter().filter(points).collect();
            let rows = || note.parts.iter().flat_map(|part| part.text.lines());
            if !links.is_empty() {
                let row = rows().find(|row| links.iter().any(|link| row.contains(link.as_str())));
                found.push(mention(row.unwrap_or_default(), true));
            } else if title.chars().count() > 3 {
                let row = rows().find(|row| has_word(&row.to_lowercase(), &title));
                found.extend(row.map(|row| mention(row, false)));
            }
        }
        found.sort_by_key(|mention| !mention.linked);
        found
    }
}

fn has_word(line: &str, word: &str) -> bool {
    line.match_indices(word).any(|(index, _)| {
        let before = line[..index].chars().next_back().is_none_or(|letter| !letter.is_alphanumeric());
        before && line[index + word.len()..].chars().next().is_none_or(|letter| !letter.is_alphanumeric())
    })
}
