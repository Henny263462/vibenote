use super::{Vault, join, split};
use crate::files;
use crate::model::{PageRef, now};
use crate::names::free;
use anyhow::{Context, Result, bail};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use vibenote_lang::t;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Gone {
    #[serde(skip)]
    pub id: String,
    pub path: String,
    pub when: Timestamp,
    #[serde(default)]
    pub level: u8,
}

impl Vault {
    pub fn delete(&self, path: &str) -> Result<()> {
        let (folder, name) = split(path);
        if path.is_empty() || self.form(path).is_none() {
            bail!(t("There is nothing to delete here"));
        }
        let node = self.tree();
        let level = node.find(path).map_or(0, |node| node.level);
        let place = self.private("trash").join(crate::ids::fresh());
        fs::create_dir_all(&place)?;
        files::write_json(&place.join("info.json"), &Gone { id: String::new(), path: path.into(), when: now(), level })?;
        let page = self.form(path) != Some(super::Form::Folder);
        let refs = page.then(|| self.change_pages(folder, |pages| pages.clone())).transpose()?;
        if let Err(error) = files::rename(&self.at(path), &place.join(name)) {
            let _ = fs::remove_file(place.join("info.json"));
            let _ = fs::remove_dir(&place);
            return Err(error).context(t("Could not delete it, maybe the file is still open"));
        }
        if let Some(mut refs) = refs {
            refs.retain(|page| page.dir != name);
            self.change_pages(folder, |pages| *pages = refs)?;
        }
        Ok(())
    }

    pub fn lose(&self, file: &Path) -> Result<()> {
        let path = self.relative(file).context(t("There is nothing to delete here"))?;
        let place = self.private("trash").join(crate::ids::fresh());
        fs::create_dir_all(&place)?;
        files::write_json(&place.join("info.json"), &Gone { id: String::new(), path: path.clone(), when: now(), level: 0 })?;
        let done = files::rename(file, &place.join(split(&path).1));
        if done.is_err() {
            let _ = fs::remove_dir_all(&place);
        }
        Ok(done?)
    }

    pub fn trash(&self) -> Vec<Gone> {
        let Ok(entries) = fs::read_dir(self.private("trash")) else { return Vec::new() };
        let mut gone: Vec<Gone> = entries
            .flatten()
            .filter_map(|entry| {
                let info: Gone = files::read_json(&entry.path().join("info.json")).ok()?;
                Some(Gone { id: entry.file_name().to_string_lossy().into_owned(), ..info })
            })
            .collect();
        gone.sort_by(|a, b| b.id.cmp(&a.id));
        gone
    }

    pub fn restore(&self, gone: &Gone) -> Result<String> {
        let place = self.private("trash").join(&gone.id);
        let (folder, name) = split(&gone.path);
        fs::create_dir_all(self.at(folder))?;
        let ending = name.rfind('.').filter(|at| *at > 0 && place.join(name).is_file()).unwrap_or(name.len());
        let new = free(&self.at(folder), &name[..ending], &name[ending..]);
        files::rename(&place.join(name), &self.at(&join(folder, &new)))?;
        fs::remove_dir_all(&place)?;
        let path = join(folder, &new);
        if self.form(&path).is_some_and(|form| form != super::Form::Folder) {
            self.change_pages(folder, |pages| {
                pages.retain(|page| page.dir != new);
                pages.push(PageRef { dir: new.clone(), level: gone.level, ..PageRef::default() });
            })?;
        }
        Ok(path)
    }

    pub fn purge(&self, gone: &Gone) -> Result<()> {
        if gone.id.is_empty() || gone.id.contains(['/', '\\', '.']) {
            bail!(t("Unknown entry in the trash"));
        }
        Ok(fs::remove_dir_all(self.private("trash").join(&gone.id))?)
    }
}
