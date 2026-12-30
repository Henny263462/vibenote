use super::doc::{Doc, read};
use super::front::{Front, moment, take};
use super::tag::Tag;
use super::{Disk, MAIN, Page, kind_of};
use crate::files;
use crate::ink::svg;
use crate::model::{Item, Kind, Layout, Stroke};
use crate::names::{decoded, free};
use crate::vault::{Form, Vault, title};
use anyhow::{Context, Result};
use jiff::Timestamp;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use vibenote_lang::{t, tf};

pub(super) const LANGUAGE: &str = "lang";
const INK_ID: &str = "ink";
const PAGED: &[&str] = &["docx", "docm", "doc", "rtf", "odt", "pptx", "pptm", "ppt", "ppsx", "odp", "xlsx", "xlsm", "xls", "ods"];

pub(super) fn load(vault: &Vault, path: &str) -> Result<Page> {
    Ok(parse(vault, path, files::read_text(&vault.at(path))?))
}

pub(super) fn parse(vault: &Vault, path: &str, raw: String) -> Page {
    let place = vault.at(path);
    let Lay { items, texts, front } = lay(&raw);
    let mut layout = Layout { id: String::new(), title: title(path).into(), background: front.paper, ..Layout::default() };
    let born = || Timestamp::try_from(std::fs::metadata(&place).ok()?.created().ok()?).ok();
    layout.created = front.created.as_deref().and_then(moment).or_else(born).unwrap_or(layout.created);
    if let Some(created) = front.created {
        layout.rest.insert("created".into(), created.into());
    }
    if let Some(language) = front.language {
        layout.rest.insert(LANGUAGE.into(), language.into());
    }
    let empty = Disk { raw: raw.into(), ..Disk::default() };
    let mut page = Page { path: path.into(), form: Form::Doc, shared: false, layout, texts, strokes: Arc::default(), disk: empty };
    let mut strokes = Vec::new();
    for mut item in items {
        if item.kind == Kind::Ink {
            match files::read_text(&page.asset(vault, &item.src)).ok().and_then(|text| svg::read(&text)) {
                Some(sketch) => {
                    let known: std::collections::HashSet<String> = strokes.iter().map(|stroke: &Arc<Stroke>| stroke.id.clone()).collect();
                    let own: Vec<_> = sketch.strokes.into_iter().filter(|stroke| !known.contains(&stroke.id)).map(Arc::new).collect();
                    item.cover(&own);
                    strokes.extend(own);
                    page.disk.inks.push(item.src.clone());
                    page.disk.others.extend(sketch.others);
                }
                None => item.kind = Kind::Image,
            }
        }
        page.layout.items.push(item);
    }
    page.strokes = Arc::new(strokes);
    page.disk.texts = page.live_texts();
    page.disk.strokes = page.strokes.clone();
    page.disk.layout = Some(page.layout.clone());
    page
}

pub(super) struct Lay {
    pub items: Vec<Item>,
    pub texts: BTreeMap<String, Arc<str>>,
    pub front: Front,
}

pub(super) fn lay(raw: &str) -> Lay {
    let (front, body) = take(raw);
    let Doc { main, boxes } = read(&body);
    let mut items = Vec::new();
    if !main.trim().is_empty() {
        let (x, y) = (front.left.unwrap_or(0.), front.top.unwrap_or(0.));
        items.push(Item { x, y, w: front.width, locked: front.locked, ..main_item() });
    }
    let mut texts = BTreeMap::from([(String::new(), Arc::from(main))]);
    for (tag, text) in boxes {
        let mut item = placed(&tag, &text);
        item.z = items.len() as i64;
        if item.kind == Kind::Image && item.src.ends_with(".svg") && tag.class.iter().any(|class| class == "ink") {
            item.kind = Kind::Ink;
        }
        if item.kind == Kind::Ink && items.iter().any(|old: &Item| old.kind == Kind::Ink && old.src == item.src) {
            continue;
        }
        if item.kind == Kind::Text {
            item.src = item.id.clone();
            texts.insert(item.src.clone(), text.into());
        }
        items.push(item);
    }
    Lay { items, texts, front }
}

fn short() -> String {
    crate::ids::fresh()[22..].to_lowercase()
}

pub(super) fn main_item() -> Item {
    Item { id: MAIN.into(), kind: Kind::Text, ..Item::default() }
}

pub fn thing(text: &str) -> Option<(Kind, String, Option<u32>)> {
    let line = text.trim();
    let (target, wiki) = match line.strip_prefix("![[").and_then(|rest| rest.strip_suffix("]]")) {
        Some(inner) => (inner.split('|').next()?, true),
        None => (line.strip_prefix("![")?.strip_suffix(')')?.split_once("](")?.1, false),
    };
    if target.contains(['\n', '[', ']']) || target.contains("://") || target.starts_with("data:") {
        return None;
    }
    let (name, anchor) = target.split_once('#').unwrap_or((target, ""));
    let name = if wiki { name.trim().to_string() } else { decoded(name.trim().trim_start_matches('<').trim_end_matches('>')) };
    let ending = name.rsplit_once('.')?.1;
    let real = (1..=5).contains(&ending.len()) && ending.chars().all(char::is_alphanumeric) && ending.contains(char::is_alphabetic);
    let kind = kind_of(&name).filter(|kind| real && !matches!(kind, Kind::Text | Kind::Ink))?;
    let kind = if anchor.starts_with("page=") && PAGED.contains(&ending.to_lowercase().as_str()) { Kind::Pdf } else { kind };
    let page = (kind == Kind::Pdf).then(|| anchor.strip_prefix("page=").and_then(|page| page.parse().ok()).unwrap_or(1));
    Some((kind, name, page))
}

fn usual(item: &Item) -> String {
    format!("![[{}{}]]", item.src, item.page.map(|page| format!("#page={page}")).unwrap_or_default())
}

fn placed(tag: &Tag, text: &str) -> Item {
    let mut item = Item { id: tag.id.clone(), kind: Kind::Text, x: tag.spot[0], y: tag.spot[1], w: tag.wide, h: tag.high, ..Item::default() };
    if let Some((kind, src, page)) = thing(text).filter(|(_, src, _)| !crate::marks::is_sound(src)) {
        (item.kind, item.src, item.page) = (kind, src, page);
        if text != usual(&item) {
            item.rest.insert("raw".into(), text.into());
        }
    }
    item.locked = tag.class.iter().any(|class| class == "locked");
    let others: Vec<&str> = tag.class.iter().map(String::as_str).filter(|class| *class != "locked" && *class != "ink").collect();
    for (key, value) in [("class", others.join(" ")), ("style", tag.style.clone()), ("attrs", tag.attrs.clone())] {
        if !value.is_empty() {
            item.rest.insert(key.into(), value.into());
        }
    }
    item
}

impl Page {
    pub(super) fn save_leaf(&mut self, vault: &Vault) -> Result<Vec<String>> {
        self.save_svg(vault)?;
        self.order();
        let raw = self.source();
        let file = vault.at(&self.path);
        let mut clashes = Vec::new();
        if let Some(other) = super::keep::foreign(&file, Some(&self.disk.raw), &raw) {
            let folder = file.parent().context(t("Page without a folder"))?;
            let name = free(folder, &tf("{} (conflict)", &[&title(&self.path)]), ".md");
            files::write(&folder.join(&name), other.as_bytes())?;
            clashes.push(name);
        }
        files::write(&file, raw.as_bytes())?;
        self.texts = self.live_texts();
        self.disk.raw = raw.into();
        self.disk.texts = self.texts.clone();
        self.disk.layout = Some(self.layout.clone());
        Ok(clashes)
    }

    pub fn source(&self) -> String {
        let own = self.item(MAIN);
        let main = self.texts.get("").filter(|text| own.is_some() || text.trim().is_empty()).map(|text| text.to_string()).unwrap_or_default();
        let boxes = self.layout.items.iter().filter(|item| item.id != MAIN).map(|item| (tag(item), self.content(item)));
        let main_is_blank = main.trim().is_empty();
        let body = Doc { main, boxes: boxes.collect() }.write();
        let own = own.filter(|_| !main_is_blank);
        let spot = |value: f32| Some(value).filter(|value| *value != 0.);
        let (left, top) = (own.and_then(|item| spot(item.x)), own.and_then(|item| spot(item.y)));
        let (width, locked) = (own.and_then(|item| item.w), own.is_some_and(|item| item.locked));
        let created = self.layout.rest.get("created").and_then(Value::as_str).map(String::from);
        Front { created, paper: self.layout.background, left, top, width, locked, language: self.language().map(String::from) }.put(&body)
    }

    pub fn language(&self) -> Option<&str> {
        self.layout.rest.get(LANGUAGE).and_then(Value::as_str)
    }

    pub fn speak(&mut self, language: Option<&str>) {
        match language {
            Some(language) => drop(self.layout.rest.insert(LANGUAGE.into(), language.into())),
            None => drop(self.layout.rest.remove(LANGUAGE)),
        }
    }

    fn content(&self, item: &Item) -> String {
        if item.kind == Kind::Text {
            return self.text(item).map(|text| text.to_string()).unwrap_or_default();
        }
        let raw = item.rest.get("raw").and_then(Value::as_str);
        let same = |(_, src, page): (Kind, String, Option<u32>)| src == item.src && page == item.page;
        match raw.filter(|raw| thing(raw).is_some_and(same)) {
            Some(raw) => raw.into(),
            None => usual(item),
        }
    }

    pub(super) fn save_svg(&mut self, vault: &Vault) -> Result<()> {
        let old = self.disk.inks.first().cloned();
        if self.strokes == self.disk.strokes && (old.is_some() || self.strokes.is_empty()) {
            return Ok(());
        }
        let all = self.disk.inks.clone();
        for ink in &all {
            if let Some(sketch) = files::read_text(&self.asset(vault, ink)).ok().and_then(|text| svg::read(&text)) {
                self.merge(sketch.strokes);
            }
        }
        for extra in all.iter().skip(1).map(|ink| self.asset(vault, ink)).filter(|file| file.is_file()) {
            std::fs::remove_file(extra)?;
        }
        self.disk.inks.truncate(1);
        let id = self.layout.items.iter().find(|item| item.kind == Kind::Ink).map_or(INK_ID.into(), |item| item.id.clone());
        self.layout.items.retain(|item| item.kind != Kind::Ink);
        if self.strokes.is_empty() && self.disk.others.is_empty() {
            if let Some(file) = old.map(|old| self.asset(vault, &old)).filter(|file| file.is_file()) {
                std::fs::remove_file(file)?;
            }
            self.disk.inks.clear();
        } else if self.strokes.is_empty() {
            files::write(&self.asset(vault, &self.disk.inks[0]), svg::write(&[], &self.disk.others).as_bytes())?;
        } else {
            let text = Some(svg::write(&self.strokes, &self.disk.others)).filter(|text| svg::read(text).is_some());
            let text = text.unwrap_or_else(|| svg::write(&self.strokes, &[]));
            let src = match old {
                Some(old) => old,
                None => self.store_asset(vault, &self.own_name(title(&self.path), "svg"), b"")?,
            };
            files::write(&self.asset(vault, &src), text.as_bytes())?;
            let mut item = Item { id, z: self.top() + 1, ..Item::new(Kind::Ink, src.clone(), 0., 0.) };
            item.cover(&self.strokes);
            self.layout.items.push(item);
            self.disk.inks = vec![src];
        }
        self.disk.strokes = self.strokes.clone();
        Ok(())
    }

    pub fn fresh(&self) -> String {
        if self.form == Form::Board {
            return crate::ids::fresh();
        }
        if self.shared {
            return std::iter::repeat_with(|| format!("b{}", short())).find(|id| self.item(id).is_none()).unwrap_or_default();
        }
        let numbers = self.layout.items.iter().filter_map(|item| item.id.strip_prefix('b')?.parse::<u32>().ok());
        format!("b{}", numbers.max().unwrap_or(0) + 1)
    }

    pub fn own_name(&self, stem: &str, ending: &str) -> String {
        if self.shared { format!("{stem} {}.{ending}", short()) } else { format!("{stem}.{ending}") }
    }

    pub fn mark(&self) -> Arc<str> {
        self.disk.raw.clone()
    }

    pub fn is_main(&self, id: &str) -> bool {
        self.form == Form::Doc && id == MAIN
    }

    pub fn is_simple(&self) -> bool {
        let calm = |item: &Item| item.id == MAIN && item.x == 0. && item.y == 0.;
        self.form == Form::Doc && self.layout.items.iter().all(calm) && self.strokes.is_empty()
    }
}

fn tag(item: &Item) -> Tag {
    let rest = |key: &str| item.rest.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut class: Vec<String> = Vec::new();
    if item.kind == Kind::Ink {
        class.push("ink".into());
    }
    if item.locked {
        class.push("locked".into());
    }
    class.extend(rest("class").split_whitespace().map(String::from));
    Tag { id: item.id.clone(), spot: [item.x, item.y], wide: item.w, high: item.h, class, style: rest("style"), attrs: rest("attrs") }
}
