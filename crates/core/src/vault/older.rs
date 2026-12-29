use super::{Form, Node, Vault, join, split};
use crate::files;
use crate::index::{Index, relink};
use crate::model::{ASSETS, Ink, Kind, LAYOUT, PageRef};
use crate::names::{decoded, free, hidden};
use crate::page::{Done, LOOSE, Page, history};
use anyhow::{Result, bail};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use vibenote_lang::tf;

const FORMATS: [&str; 2] = ["vibenote/page@1", "blatt/page@1"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Renewed {
    pub moved: Vec<(String, String)>,
    pub kept: Vec<String>,
}

impl Vault {
    pub fn old_pages(&self, tree: &Node) -> Vec<String> {
        let ours = |path: &str| {
            let layout = files::read_json::<serde_json::Value>(&self.at(path).join(LAYOUT));
            layout.is_ok_and(|layout| layout["format"].as_str().is_some_and(|format| FORMATS.contains(&format)))
        };
        tree.pages().into_iter().filter(|page| page.form == Form::Board && ours(&page.path)).map(|page| page.path.clone()).collect()
    }

    pub fn renew(&self, count: &AtomicUsize) -> Result<Renewed> {
        let tree = self.tree();
        let old = self.old_pages(&tree);
        let mut done = Renewed::default();
        if old.is_empty() {
            return Ok(done);
        }
        let before = Index::build(self, &tree, &Index::default());
        let mut folders: Vec<&str> = old.iter().map(|path| split(path).0).collect();
        folders.sort_unstable();
        folders.dedup();
        for folder in folders {
            let first = done.moved.len();
            let refs = self.change_pages(folder, |pages| pages.clone())?;
            for path in old.iter().filter(|path| split(path).0 == folder) {
                match self.fits(path).and_then(|_| self.swap(path)) {
                    Ok(new) => done.moved.push((path.clone(), new)),
                    Err(_) => done.kept.push(path.clone()),
                }
                count.fetch_add(1, Ordering::Relaxed);
            }
            self.reorder(folder, refs, &done.moved[first..])?;
        }
        if !done.moved.is_empty() {
            let after = Index::build(self, &self.tree(), &Index::default());
            relink(self, &before, &after, &done.moved)?;
        }
        Ok(done)
    }

    fn fits(&self, path: &str) -> Result<()> {
        let page = Page::load(self, path)?;
        let texts: String = page.texts.values().map(|text| decoded(text) + "\n").collect();
        let place = self.at(path);
        for (folder, front) in [(place.clone(), ""), (place.join(ASSETS), "assets/")] {
            for (name, file) in names(&folder)? {
                let src = format!("{front}{name}");
                let known = page.layout.items.iter().any(|item| item.src.trim_start_matches("./") == src);
                let named = !name.to_lowercase().ends_with(".md") && texts.contains(&name);
                let usual = front.is_empty() && if file { name == LAYOUT } else { name == ASSETS };
                if !(usual || file && (known || named)) {
                    bail!(tf("{} does not fit into a Markdown file", &[&src]));
                }
            }
        }
        Ok(())
    }

    fn check(&self, page: &Page) -> Result<()> {
        for item in &page.layout.items {
            let file = page.asset(self, &item.src);
            if !file.is_file() {
                continue;
            }
            match item.kind {
                Kind::Text => drop(files::read_text(&file)?),
                Kind::Ink => drop(files::read_json::<Ink>(&file)?),
                _ => drop(fs::File::open(&file)?),
            }
        }
        Ok(())
    }

    pub fn recast(&self, path: &str) -> Result<String> {
        let source = Page::load(self, path)?;
        self.check(&source)?;
        let (folder, name) = split(path);
        let new = join(folder, &free(&self.at(folder), name, ".md"));
        let file = self.at(&new);
        let (mut page, mut done) = (Page::blank(self, &new), Done::new());
        if !source.layout.rest.contains_key(LOOSE) {
            page.layout.rest.insert("created".into(), source.layout.created.to_string().into());
        }
        page.take_with(self, &source, |text| text.into(), &mut done)?;
        page.save(self)?;
        let mut rest = || -> Result<()> {
            if !file.exists() {
                files::write(&file, page.source().as_bytes())?;
            }
            history::carry(self, &source, &page, &mut done)?;
            let time = std::time::SystemTime::from(source.layout.modified);
            Ok(fs::File::options().write(true).open(&file)?.set_modified(time)?)
        };
        if let Err(error) = rest() {
            let _ = fs::remove_file(&file);
            return Err(error);
        }
        Ok(new)
    }

    pub fn convert(&self, path: &str) -> Result<String> {
        if self.form(path) != Some(Form::Board) {
            return Ok(path.into());
        }
        let folder = split(path).0;
        let refs = self.change_pages(folder, |pages| pages.clone())?;
        let new = self.swap(path)?;
        self.reorder(folder, refs, &[(path.into(), new.clone())])?;
        Ok(new)
    }

    fn reorder(&self, folder: &str, mut refs: Vec<PageRef>, moved: &[(String, String)]) -> Result<()> {
        for page in &mut refs {
            if let Some((_, new)) = moved.iter().find(|(old, _)| split(old).1 == page.dir) {
                page.dir = split(new).1.into();
            }
        }
        self.change_pages(folder, |pages| *pages = refs)
    }

    fn swap(&self, path: &str) -> Result<String> {
        let attic = self.private("replaced");
        fs::create_dir_all(&attic)?;
        let (place, stored) = (self.at(path), attic.join(free(&attic, &path.replace('/', "~"), "")));
        files::rename(&place, &stored)?;
        files::rename(&stored, &place)?;
        let new = self.recast(path)?;
        if let Err(error) = files::rename(&place, &stored) {
            let _ = fs::remove_file(self.at(&new));
            bail!(error);
        }
        Ok(new)
    }
}

fn names(folder: &Path) -> Result<Vec<(String, bool)>> {
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !hidden(&name) {
            out.push((name, entry.file_type()?.is_file()));
        }
    }
    Ok(out)
}
