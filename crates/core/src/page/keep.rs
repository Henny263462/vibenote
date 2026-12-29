use super::Page;
use crate::files;
use crate::model::{ASSETS, INK, Ink, Item, Kind, LAYOUT, Stroke, now};
use crate::names::{clean, free, slug};
use crate::vault::{Form, Vault, split};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vibenote_lang::{every, t, tf};

impl Page {
    pub fn save(&mut self, vault: &Vault) -> Result<Vec<String>> {
        if !self.is_changed() {
            return Ok(Vec::new());
        }
        if self.form == Form::Doc {
            return self.save_doc(vault);
        }
        let place = vault.at(&self.path);
        fs::create_dir_all(&place)?;
        self.name_texts(&place);
        let mut clashes = Vec::new();
        let texts = self.live_texts();
        for (src, text) in &texts {
            let file = vault.at(&format!("{}/{src}", self.path));
            if self.disk.texts.get(src) == Some(text) && file.exists() {
                continue;
            }
            if let Some(other) = foreign(&file, self.disk.texts.get(src).map(|old| &**old), text) {
                let name = free(&place, &tf("{} (conflict)", &[&src.trim_end_matches(".md")]), ".md");
                files::write(&place.join(&name), other.as_bytes())?;
                clashes.push(name);
            }
            files::write(&file, text.as_bytes())?;
        }
        self.save_ink(&place)?;
        self.save_assets(vault, &place)?;
        self.layout.modified = now();
        files::write_json(&place.join(LAYOUT), &self.layout)?;
        for src in self.disk.texts.keys().filter(|src| !texts.contains_key(*src)) {
            let file = place.join(src);
            if fs::exists(&file).unwrap_or(false) {
                fs::remove_file(file)?;
            }
        }
        self.disk.texts = texts;
        self.disk.layout = Some(self.layout.clone());
        Ok(clashes)
    }

    fn save_doc(&mut self, vault: &Vault) -> Result<Vec<String>> {
        let text = self.texts.get("").cloned().unwrap_or_default();
        let file = vault.at(&self.path);
        let mut clashes = Vec::new();
        if let Some(other) = foreign(&file, self.disk.texts.get("").map(|old| &**old), &text) {
            let folder = file.parent().context(t("Page without a folder"))?;
            let name = free(folder, &tf("{} (conflict)", &[&crate::vault::title(&self.path)]), ".md");
            files::write(&folder.join(&name), other.as_bytes())?;
            clashes.push(name);
        }
        files::write(&file, text.as_bytes())?;
        self.disk.texts = self.texts.clone();
        Ok(clashes)
    }

    fn name_texts(&mut self, place: &Path) {
        for item in self.layout.items.iter_mut().filter(|item| item.kind == Kind::Text && item.src.starts_with("neu-")) {
            let Some(text) = self.texts.get(&item.src) else { continue };
            let Some(line) = text.lines().find(|line| line.chars().any(char::is_alphanumeric)) else { continue };
            let known = self.disk.texts.contains_key(&item.src);
            let mut name = free(place, &slug(line), ".md");
            let mut number = 2;
            while self.texts.contains_key(&name) {
                name = free(place, &format!("{}-{number}", slug(line)), ".md");
                number += 1;
            }
            if known && text.lines().count() < 2 {
                continue;
            }
            if let Some(text) = self.texts.remove(&item.src) {
                self.texts.insert(name.clone(), text);
                item.src = name;
            }
        }
    }

    fn save_ink(&mut self, place: &Path) -> Result<()> {
        if Arc::ptr_eq(&self.strokes, &self.disk.strokes) || self.strokes == self.disk.strokes {
            return Ok(());
        }
        let main = self.disk.inks.first().cloned().unwrap_or_else(|| free(place, "zeichnung", INK));
        let old = files::read_json::<Ink>(&place.join(&main)).map(|ink| ink.strokes).unwrap_or_default();
        let known = |stroke: &Stroke| self.disk.strokes.iter().chain(self.strokes.iter()).any(|other| other.id == stroke.id);
        let foreign: Vec<Arc<Stroke>> = old.into_iter().filter(|stroke| !known(stroke)).map(Arc::new).collect();
        if !foreign.is_empty() {
            Arc::make_mut(&mut self.strokes).extend(foreign);
        }
        let mut ink = Ink { strokes: self.strokes.iter().map(|stroke| (**stroke).clone()).collect(), ..self.disk.ink.clone() };
        if ink.format.is_empty() {
            ink.format = "vibenote/ink@1".into();
        }
        files::write(&place.join(&main), &lines(&ink)?)?;
        for other in self.disk.inks.iter().skip(1) {
            fs::remove_file(place.join(other))?;
        }
        self.layout.items.retain(|item| item.kind != Kind::Ink || item.src == main);
        if !self.layout.items.iter().any(|item| item.kind == Kind::Ink) {
            let mut item = Item::new(Kind::Ink, main.clone(), 0., 0.);
            item.z = self.top() + 1;
            self.layout.items.push(item);
        }
        self.disk.inks = vec![main];
        self.disk.strokes = self.strokes.clone();
        Ok(())
    }

    fn save_assets(&mut self, vault: &Vault, place: &Path) -> Result<()> {
        let attic = vault.private("attic").join(&self.layout.id);
        let live: std::collections::BTreeSet<String> =
            self.layout.items.iter().filter(|item| !matches!(item.kind, Kind::Text | Kind::Ink)).map(|item| item.src.clone()).collect();
        for src in self.disk.assets.difference(&live) {
            let file = place.join(src);
            if file.is_file() {
                fs::create_dir_all(&attic)?;
                files::rename(&file, &attic.join(split(src).1))?;
            }
        }
        for src in live.difference(&self.disk.assets) {
            let (file, stored) = (place.join(src), attic.join(split(src).1));
            if !file.exists() && stored.is_file() {
                fs::create_dir_all(file.parent().context(t("Attachment without a folder"))?)?;
                files::rename(&stored, &file)?;
            }
        }
        self.disk.assets = live;
        Ok(())
    }

    pub fn store_asset(&self, vault: &Vault, name: &str, data: &[u8]) -> Result<String> {
        let (folder, front) = self.asset_folder(vault);
        let name = clean(name);
        let (stem, ending) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(stem, ending)| (stem, format!(".{ending}")));
        let name = free(&folder, stem, &ending);
        files::write(&folder.join(&name), data)?;
        Ok(format!("{front}{name}"))
    }

    fn asset_folder(&self, vault: &Vault) -> (PathBuf, String) {
        if self.form == Form::Board {
            return (vault.at(&self.path).join(ASSETS), "assets/".into());
        }
        let folder = vault.at(split(&self.path).0);
        let name = every("Attachments").find(|name| folder.join(name).is_dir()).unwrap_or(t("Attachments"));
        (folder.join(name), format!("{name}/"))
    }

    pub fn asset(&self, vault: &Vault, src: &str) -> PathBuf {
        let near = if self.form == Form::Board { vault.at(&format!("{}/{src}", self.path)) } else { vault.at(split(&self.path).0).join(src) };
        if near.exists() {
            return near;
        }
        let inside = vault.at(&self.path).join(ASSETS).join(src);
        if inside.exists() { inside } else { vault.at(src) }
    }
}

fn foreign(file: &Path, known: Option<&str>, new: &str) -> Option<String> {
    let now = files::read_text(file).ok()?;
    (Some(now.as_str()) != known && now != new && !now.trim().is_empty()).then_some(now)
}

fn lines(ink: &Ink) -> Result<Vec<u8>> {
    let mut head = serde_json::to_value(Ink { strokes: Vec::new(), ..ink.clone() })?;
    if let Some(head) = head.as_object_mut() {
        head.remove("strokes");
    }
    let head = serde_json::to_string(&head)?;
    let strokes: Vec<String> = ink.strokes.iter().map(serde_json::to_string).collect::<Result<_, _>>()?;
    Ok(format!("{},\n\"strokes\":[\n{}\n]}}\n", head.trim_end_matches('}'), strokes.join(",\n")).into_bytes())
}
