use super::{DOC_WIDTH, MAIN, Page};
use crate::model::{Item, Kind};
use crate::refs::swap;
use crate::vault::{Form, Vault, join, split};
use anyhow::{Context, Error, Result};
use std::collections::HashMap;
use std::sync::Arc;
use vibenote_lang::tf;

pub const LOOSE: &str = "loose";

pub type Done = HashMap<String, Option<String>>;

struct Carry<'a> {
    vault: &'a Vault,
    source: &'a Page,
    done: &'a mut Done,
    failed: Option<Error>,
}

impl Carry<'_> {
    fn file(&mut self, page: &Page, src: &str) -> Option<String> {
        if let Some(known) = self.done.get(src) {
            return known.clone();
        }
        let file = self.source.asset(self.vault, src);
        let new = if !file.is_file() || src.to_lowercase().ends_with(".md") {
            None
        } else if self.source.form == Form::Board && file.starts_with(self.vault.at(&self.source.path)) {
            let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let read = std::fs::read(&file).with_context(|| tf("{} cannot be read", &[&file.display()]));
            read.and_then(|data| page.store_asset(self.vault, &name, &data)).map_err(|error| self.failed = Some(error)).ok()
        } else if split(&self.source.path).0 == split(&page.path).0 {
            None
        } else {
            self.vault.relative(&file)
        };
        self.done.insert(src.into(), new.clone());
        new
    }
}

impl Page {
    pub fn take(&mut self, vault: &Vault, source: &Page, fill: impl Fn(&str) -> String) -> Result<()> {
        self.take_with(vault, source, fill, &mut Done::new())
    }

    pub fn take_with(&mut self, vault: &Vault, source: &Page, fill: impl Fn(&str) -> String, done: &mut Done) -> Result<()> {
        let mut carry = Carry { vault, source, done, failed: None };
        self.layout.background = source.layout.background;
        self.strokes = source.strokes.clone();
        self.layout.items.retain(|item| item.id == MAIN);
        self.texts.retain(|src, _| src.is_empty());
        let mut items: Vec<&Item> = source.layout.items.iter().filter(|item| item.kind != Kind::Ink).collect();
        items.sort_by_key(|item| item.z);
        let main = match source.form {
            Form::Doc => source.item(MAIN),
            _ if source.layout.rest.contains_key(LOOSE) => None,
            _ => {
                let near =
                    items.iter().filter(|item| item.kind == Kind::Text && !item.locked && item.x.abs() <= 80. && (-40. ..=120.).contains(&item.y));
                near.min_by(|a, b| a.y.total_cmp(&b.y)).copied().filter(|main| {
                    let right = main.x + main.w.unwrap_or(DOC_WIDTH);
                    items.iter().all(|item| item.id == main.id || item.locked || item.x > right || item.y < main.y)
                })
            }
        };
        let shift = main.filter(|_| source.form == Form::Board).map_or([0., 0.], |main| [main.x, main.y]);
        let own = source.form == Form::Board;
        for item in items {
            let text = source.text(item).map(|text| {
                let text = fill(text);
                let text = swap(&text, |src, wiki| carry.file(self, src).map(|new| if own { new } else { address(split(&self.path).0, &new, wiki) }))
                    .unwrap_or(text);
                Arc::<str>::from(if own { text.trim_end() } else { &text })
            });
            if main.is_some_and(|main| main.id == item.id) {
                self.texts.insert(String::new(), text.unwrap_or_default());
                let wide = item.w.unwrap_or(DOC_WIDTH);
                if let Some(own) = self.item_mut(MAIN) {
                    own.w = Some(wide);
                }
                continue;
            }
            let mut new = Item { id: self.fresh(), x: item.x - shift[0], y: item.y - shift[1], z: self.top() + 1, ..item.clone() };
            if new.kind == Kind::Text {
                new.src = new.id.clone();
                let Some(text) = text else { continue };
                self.texts.insert(new.src.clone(), text);
            } else if let Some(src) = carry.file(self, &item.src) {
                new.src = src;
            }
            self.layout.items.push(new);
        }
        if shift != [0., 0.] && !self.strokes.is_empty() {
            let moved = self.strokes.iter().map(|stroke| crate::ink::change(stroke, |spot| [spot[0] - shift[0], spot[1] - shift[1]], 1.));
            self.strokes = Arc::new(moved.map(Arc::new).collect());
        }
        carry.failed.map_or(Ok(()), Err)
    }
}

pub fn rehome(vault: &Vault, text: &str, old: &str, new: &str) -> Option<String> {
    let (from, to) = (split(old).0, split(new).0);
    if from == to {
        return None;
    }
    swap(text, |src, wiki| {
        let file = join(from, src);
        let real = !src.contains("..") && !src.to_lowercase().ends_with(".md") && vault.at(&file).is_file();
        real.then(|| address(to, &file, wiki))
    })
}

fn address(home: &str, file: &str, wiki: bool) -> String {
    if wiki {
        return file.into();
    }
    let shared = home.split('/').zip(split(file).0.split('/')).take_while(|(a, b)| a == b && !a.is_empty()).count();
    let ups = home.split('/').filter(|part| !part.is_empty()).count() - shared;
    format!("{}{}", "../".repeat(ups), file.split('/').skip(shared).collect::<Vec<_>>().join("/"))
}
