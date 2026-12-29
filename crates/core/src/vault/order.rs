use super::{Form, Vault, split, tree::meta};
use crate::files;
use crate::model::{FolderMeta, GROUP, PageRef, SECTION};
use anyhow::Result;

pub const DEEPEST: u8 = 4;

impl Vault {
    pub(super) fn change_meta(&self, folder: &str, change: impl FnOnce(&mut FolderMeta)) -> Result<()> {
        let place = self.at(folder);
        let mut meta = meta(&place).unwrap_or_default();
        change(&mut meta);
        let section = place.join(SECTION).exists() || (!place.join(GROUP).exists() && !meta.pages.is_empty());
        if section && place.join(GROUP).exists() && !place.join(SECTION).exists() {
            std::fs::remove_file(place.join(GROUP))?;
        }
        let kind = if section { "section" } else { "group" };
        if meta.format.is_empty() {
            meta.format = format!("vibenote/{kind}@1");
        }
        if meta.id.is_empty() {
            meta.id = crate::ids::fresh();
        }
        files::write_json(&place.join(if section { SECTION } else { GROUP }), &meta)
    }

    fn refs(&self, folder: &str) -> Vec<PageRef> {
        let known = if folder.is_empty() { self.book().pages } else { meta(&self.at(folder)).unwrap_or_default().pages };
        let tree = self.tree();
        let Some(node) = tree.find(folder) else { return known };
        let pages = node.children.iter().filter(|child| child.form != Form::Folder);
        pages
            .map(|page| {
                let dir = split(&page.path).1.to_string();
                let old = known.iter().find(|known| known.dir == dir).cloned();
                PageRef { level: page.level, dir, rest: old.map(|old| old.rest).unwrap_or_default() }
            })
            .collect()
    }

    pub(super) fn change_pages<T>(&self, folder: &str, change: impl FnOnce(&mut Vec<PageRef>) -> T) -> Result<T> {
        let mut pages = self.refs(folder);
        let answer = change(&mut pages);
        let mut deepest = 0;
        for page in &mut pages {
            page.level = page.level.min(deepest);
            deepest = (page.level + 1).min(DEEPEST);
        }
        if folder.is_empty() {
            let mut book = self.book();
            book.pages = pages;
            self.keep_book(book)?;
        } else {
            self.change_meta(folder, |meta| meta.pages = pages)?;
        }
        Ok(answer)
    }

    pub(super) fn change_order(&self, folder: &str, change: impl FnOnce(&mut Vec<String>)) -> Result<()> {
        let tree = self.tree();
        let folders = tree.find(folder).map(|node| node.children.iter().filter(|child| child.form == Form::Folder));
        let mut order: Vec<String> = folders.into_iter().flatten().map(|child| child.name.clone()).collect();
        change(&mut order);
        if folder.is_empty() {
            let mut book = self.book();
            book.order = order;
            return self.keep_book(book);
        }
        self.change_meta(folder, |meta| meta.order = order)
    }

    pub fn indent(&self, path: &str, deeper: bool) -> Result<()> {
        let (folder, name) = split(path);
        self.change_pages(folder, |pages| {
            let Some(index) = pages.iter().position(|page| page.dir == name) else { return };
            let family = family(pages, index);
            let level = pages[index].level;
            let above = index.checked_sub(1).map(|above| pages[above].level);
            let fits = if deeper { above.is_some_and(|above| level <= above && level < DEEPEST) } else { level > 0 };
            if fits {
                for page in &mut pages[index..index + family] {
                    page.level = if deeper { (page.level + 1).min(DEEPEST) } else { page.level.saturating_sub(1) };
                }
            }
        })
    }
}

pub(super) fn family(pages: &[PageRef], index: usize) -> usize {
    let level = pages[index].level;
    1 + pages[index + 1..].iter().take_while(|page| page.level > level).count()
}
