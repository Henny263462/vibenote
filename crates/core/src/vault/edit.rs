use super::order::family;
use super::{Form, Vault, join, split};
use crate::files;
use crate::model::{LAYOUT, Layout, PageRef};
use crate::names::{clean, free};
use crate::page::{LOOSE, Page, history, rehome};
use anyhow::{Result, bail};
use std::fs;
use vibenote_lang::{t, tf};

impl Vault {
    pub fn form(&self, path: &str) -> Option<Form> {
        let place = self.at(path);
        if place.is_file() {
            path.ends_with(".md").then_some(Form::Doc)
        } else if place.join(LAYOUT).is_file() {
            Some(Form::Board)
        } else {
            place.is_dir().then_some(Form::Folder)
        }
    }

    pub fn new_folder(&self, parent: &str, name: &str, color: Option<&str>) -> Result<String> {
        let name = free(&self.at(parent), &clean(name), "");
        let path = join(parent, &name);
        fs::create_dir_all(self.at(&path))?;
        self.change_meta(&path, |meta| meta.color = color.map(Into::into))?;
        self.change_order(parent, |order| {
            order.retain(|known| *known != name);
            order.push(name);
        })?;
        Ok(path)
    }

    pub fn new_page(&self, folder: &str, name: &str, form: Form, after: Option<&str>, deeper: bool) -> Result<String> {
        let ending = if form == Form::Doc { ".md" } else { "" };
        let name = free(&self.at(folder), &clean(name), ending);
        let path = join(folder, &name);
        self.change_pages(folder, |pages| {
            let above = after.and_then(|after| pages.iter().position(|page| page.dir == split(after).1));
            let level = above.map_or(0, |above| pages[above].level + deeper as u8);
            let place = above.map_or(pages.len(), |above| above + if deeper { 1 } else { family(pages, above) });
            pages.insert(place, PageRef { dir: name.clone(), level, ..PageRef::default() });
        })?;
        match form {
            Form::Doc => files::write(&self.at(&path), format!("---\ncreated: {}\n---\n", crate::now().strftime("%Y-%m-%dT%H:%M:%S%:z")).as_bytes())?,
            _ => files::write_json(&self.at(&path).join(LAYOUT), &Layout { title: name, ..Layout::default() })?,
        }
        Ok(path)
    }

    pub fn rename(&self, path: &str, name: &str) -> Result<String> {
        let (folder, old) = split(path);
        let form = self.form(path);
        let ending = if form == Some(Form::Doc) { ".md" } else { "" };
        let wanted = format!("{}{ending}", clean(name));
        if wanted == old || path.is_empty() {
            return Ok(path.into());
        }
        let same = wanted.to_lowercase() == old.to_lowercase();
        let new = if same { wanted } else { free(&self.at(folder), &clean(name), ending) };
        let refs = (form != Some(Form::Folder)).then(|| self.change_pages(folder, |pages| pages.clone())).transpose()?;
        let order = if form == Some(Form::Folder) { Some(self.folder_names(folder)) } else { None };
        files::rename(&self.at(path), &self.at(&join(folder, &new)))?;
        if let Some(mut refs) = refs {
            refs.iter_mut().filter(|page| page.dir == old).for_each(|page| page.dir = new.clone());
            self.change_pages(folder, |pages| *pages = refs)?;
        }
        if let Some(mut names) = order {
            names.iter_mut().filter(|name| *name == old).for_each(|name| *name = new.clone());
            self.change_order(folder, |order| *order = names)?;
        }
        let old = path;
        let path = join(folder, &new);
        history::rename(self, old, &path);
        if form == Some(Form::Board) {
            self.retitle(&path, &new)?;
        }
        Ok(path)
    }

    fn retitle(&self, path: &str, title: &str) -> Result<()> {
        let file = self.at(path).join(LAYOUT);
        let mut layout: Layout = files::read_json(&file)?;
        layout.title = title.into();
        files::write_json(&file, &layout)
    }

    fn folder_names(&self, folder: &str) -> Vec<String> {
        let tree = self.tree();
        let node = tree.find(folder);
        node.map(|node| node.children.iter().filter(|child| child.form == Form::Folder).map(|child| child.name.clone()).collect()).unwrap_or_default()
    }

    pub fn paint(&self, folder: &str, color: Option<&str>, icon: Option<&str>) -> Result<()> {
        self.change_meta(folder, |meta| (meta.color, meta.icon) = (color.map(Into::into), icon.map(Into::into)))
    }

    pub fn place(&self, path: &str, folder: &str, before: Option<&str>) -> Result<String> {
        let form = self.form(path);
        if folder == path || folder.starts_with(&format!("{path}/")) {
            bail!(t("A folder does not fit into itself"));
        }
        if !folder.is_empty() && self.form(folder) != Some(Form::Folder) {
            bail!(t("The target is not a folder"));
        }
        let before = before.map(|path| split(path).1.to_string());
        if form == Some(Form::Folder) {
            let new = self.carry(path, folder)?;
            let name = split(&new).1.to_string();
            self.change_order(folder, |order| {
                order.retain(|known| *known != name);
                let place = before.and_then(|before| order.iter().position(|known| *known == before)).unwrap_or(order.len());
                order.insert(place, name);
            })?;
            return Ok(new);
        }
        let (old, name) = split(path);
        let mut moved = self.change_pages(old, |pages| {
            let index = pages.iter().position(|page| page.dir == name)?;
            Some(pages.drain(index..index + family(pages, index)).collect::<Vec<_>>())
        })?;
        let Some(moved) = moved.as_mut().filter(|moved| !moved.is_empty()) else { bail!(t("This page no longer exists")) };
        let lowest = moved[0].level;
        for page in moved.iter_mut() {
            page.level -= lowest;
            page.dir = split(&self.carry(&join(old, &page.dir), folder)?).1.into();
        }
        let first = join(folder, &moved[0].dir);
        self.change_pages(folder, |pages| {
            pages.retain(|page| !moved.iter().any(|new| new.dir == page.dir));
            let place = before.and_then(|before| pages.iter().position(|page| page.dir == before)).unwrap_or(pages.len());
            let level = pages.get(place).map_or(0, |next| next.level);
            moved.iter_mut().for_each(|page| page.level += level);
            pages.splice(place..place, moved.drain(..));
        })?;
        Ok(first)
    }

    fn carry(&self, path: &str, folder: &str) -> Result<String> {
        let (old, name) = split(path);
        if old == folder {
            return Ok(path.into());
        }
        let (stem, ending) = if self.at(path).is_file() { (super::title(path), ".md") } else { (name, "") };
        let new = join(folder, &free(&self.at(folder), stem, ending));
        let text = if ending.is_empty() { None } else { rehome(self, &files::read_text(&self.at(path))?, path, &new) };
        files::rename(&self.at(path), &self.at(&new))?;
        if let Some(text) = text {
            files::write(&self.at(&new), text.as_bytes())?;
        }
        history::rename(self, path, &new);
        Ok(new)
    }

    pub fn duplicate(&self, path: &str) -> Result<String> {
        let Some(form) = self.form(path).filter(|form| *form != Form::Folder) else { bail!(t("Only pages can be duplicated")) };
        let folder = split(path).0;
        let new = self.new_page(folder, &tf("{} copy", &[&super::title(path)]), form, Some(path), false)?;
        if form == Form::Doc {
            let source = Page::load(self, path)?;
            let mut page = Page::load(self, &new)?;
            page.take(self, &source, |text| text.into())?;
            page.save(self)?;
            return Ok(new);
        }
        files::copy_all(&self.at(path), &self.at(&new))?;
        let file = self.at(&new).join(LAYOUT);
        let mut layout: Layout = files::read_json(&file)?;
        layout.id = crate::ids::fresh();
        layout.title = super::title(&new).into();
        files::write_json(&file, &layout)?;
        Ok(new)
    }

    pub fn recast(&self, path: &str) -> Result<String> {
        let source = Page::load(self, path)?;
        let (folder, name) = split(path);
        let new = join(folder, &free(&self.at(folder), name, ".md"));
        files::write(&self.at(&new), b"")?;
        let mut page = Page::load(self, &new)?;
        if !source.layout.rest.contains_key(LOOSE) {
            page.layout.rest.insert("created".into(), source.layout.created.to_string().into());
        }
        page.take(self, &source, |text| text.into())?;
        page.save(self)?;
        let time = std::time::SystemTime::from(source.layout.modified);
        fs::File::options().write(true).open(self.at(&new))?.set_modified(time)?;
        Ok(new)
    }

    pub fn convert(&self, path: &str) -> Result<String> {
        if self.form(path) != Some(Form::Board) {
            return Ok(path.into());
        }
        let (folder, name) = split(path);
        let mut refs = self.change_pages(folder, |pages| pages.clone())?;
        let new = self.recast(path)?;
        let attic = self.private("replaced");
        fs::create_dir_all(&attic)?;
        files::rename(&self.at(path), &attic.join(free(&attic, &path.replace('/', "~"), "")))?;
        refs.iter_mut().filter(|page| page.dir == name).for_each(|page| page.dir = split(&new).1.into());
        self.change_pages(folder, |pages| *pages = refs)?;
        Ok(new)
    }
}
