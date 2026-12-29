use super::Page;
use crate::files;
use crate::model::{Layout, Stroke, now};
use crate::vault::Vault;
use anyhow::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

const GAP: i64 = 300;
const DAY: i64 = 86_400;
const LONGEST: i64 = 90 * DAY;

#[derive(Serialize, Deserialize)]
struct Stored {
    when: Timestamp,
    layout: Layout,
    texts: BTreeMap<String, String>,
    strokes: Vec<Stroke>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub when: Timestamp,
    file: PathBuf,
}

impl Version {
    pub fn plain(&self) -> String {
        let Ok(stored) = files::read_json::<Stored>(&self.file) else { return String::new() };
        let texts: Vec<&str> = stored.texts.values().map(|text| text.trim()).filter(|text| !text.is_empty()).collect();
        let ink = match stored.strokes.len() {
            0 => String::new(),
            count => format!("\n\n({count} strokes)"),
        };
        texts.join("\n\n") + &ink
    }
}

fn key(path: &str) -> String {
    path.replace('/', "~")
}

pub fn rename(vault: &Vault, old: &str, new: &str) {
    let (home, old, new) = (vault.private("history"), key(old), key(new));
    let inner = format!("{old}~");
    for entry in std::fs::read_dir(&home).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == old || name.starts_with(&inner) {
            let _ = crate::files::rename(&entry.path(), &home.join(format!("{new}{}", &name[old.len()..])));
        }
    }
}

fn folder(vault: &Vault, page: &Page) -> PathBuf {
    let key = if page.layout.id.is_empty() { key(&page.path) } else { page.layout.id.clone() };
    vault.private("history").join(key)
}

impl Page {
    pub fn remember(&self, vault: &Vault) -> Result<()> {
        let versions = self.versions(vault);
        let when = now();
        if versions.first().is_some_and(|last| when.as_second() - last.when.as_second() < GAP) {
            return Ok(());
        }
        let texts = self.disk.texts.iter().map(|(src, text)| (src.clone(), text.to_string())).collect();
        let strokes = self.disk.strokes.iter().map(|stroke| (**stroke).clone()).collect();
        let layout = self.disk.layout.clone().unwrap_or_else(|| self.layout.clone());
        let file = folder(vault, self).join(format!("{}.json", when.as_second()));
        files::write(&file, &serde_json::to_vec(&Stored { when, layout, texts, strokes })?)?;
        thin(&versions, when.as_second());
        Ok(())
    }

    pub fn versions(&self, vault: &Vault) -> Vec<Version> {
        let Ok(entries) = std::fs::read_dir(folder(vault, self)) else { return Vec::new() };
        let mut versions: Vec<Version> = entries
            .flatten()
            .filter_map(|entry| {
                let second = entry.path().file_stem()?.to_str()?.parse().ok()?;
                Some(Version { when: Timestamp::from_second(second).ok()?, file: entry.path() })
            })
            .collect();
        versions.sort_by_key(|version| std::cmp::Reverse(version.when));
        versions
    }

    pub fn return_to(&mut self, version: &Version) -> Result<()> {
        let stored: Stored = files::read_json(&version.file)?;
        self.layout.items = stored.layout.items;
        self.layout.background = stored.layout.background;
        self.texts = stored.texts.into_iter().map(|(src, text)| (src, text.into())).collect();
        self.strokes = Arc::new(stored.strokes.into_iter().map(Arc::new).collect());
        Ok(())
    }
}

fn thin(versions: &[Version], now: i64) {
    let mut day = i64::MIN;
    for version in versions {
        let second = version.when.as_second();
        let old = now - second > LONGEST;
        let double = now - second > DAY && second / DAY == day;
        day = second / DAY;
        if old || double {
            let _ = std::fs::remove_file(&version.file);
        }
    }
}
