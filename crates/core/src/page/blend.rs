use super::{MAIN, Page};
use crate::model::{Item, Kind, Paper, Stroke};
use crate::text::merge::merge;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub type Strokes = Arc<Vec<Arc<Stroke>>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub items: Vec<Item>,
    pub texts: BTreeMap<String, Arc<str>>,
    pub strokes: Strokes,
    pub paper: Paper,
    pub language: Option<String>,
}

fn pick<T: PartialEq + Clone>(own: &T, base: &T, new: &T) -> T {
    if new == base { own.clone() } else { new.clone() }
}

fn blend_item(own: &Item, base: &Item, new: &Item) -> Item {
    Item {
        id: own.id.clone(),
        kind: pick(&own.kind, &base.kind, &new.kind),
        src: pick(&own.src, &base.src, &new.src),
        x: pick(&own.x, &base.x, &new.x),
        y: pick(&own.y, &base.y, &new.y),
        w: pick(&own.w, &base.w, &new.w),
        h: pick(&own.h, &base.h, &new.h),
        z: pick(&own.z, &base.z, &new.z),
        page: pick(&own.page, &base.page, &new.page),
        locked: pick(&own.locked, &base.locked, &new.locked),
        rest: pick(&own.rest, &base.rest, &new.rest),
    }
}

fn blend_strokes(own: &Strokes, base: &Strokes, new: &Strokes) -> Strokes {
    if Arc::ptr_eq(base, new) || base == new {
        return own.clone();
    }
    if own == base {
        return new.clone();
    }
    let named = |all: &Strokes| -> HashMap<String, Arc<Stroke>> { all.iter().map(|stroke| (stroke.id.clone(), stroke.clone())).collect() };
    let (mine, old, theirs) = (named(own), named(base), named(new));
    let kept = own.iter().filter_map(|stroke| match (old.get(&stroke.id), theirs.get(&stroke.id)) {
        (Some(old), Some(new)) => Some(if new == old { stroke } else { new }.clone()),
        (Some(_), None) => None,
        _ => Some(stroke.clone()),
    });
    let fresh = new.iter().filter(|stroke| !old.contains_key(&stroke.id) && !mine.contains_key(&stroke.id)).cloned();
    Arc::new(kept.chain(fresh).collect())
}

impl Scene {
    fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    fn is_edited(&self, item: &Item, base: &Self) -> bool {
        item.kind == Kind::Text && self.texts.get(&item.src) != base.texts.get(&item.src)
    }

    pub fn blend(&self, base: &Self, new: &Self) -> Self {
        let mut done = self.clone();
        done.take_in(base, new, false);
        done
    }

    pub fn take_in(&mut self, base: &Self, new: &Self, strict: bool) {
        if base.items != new.items {
            let mut items: Vec<Item> = Vec::with_capacity(self.items.len());
            for own in &self.items {
                match (base.item(&own.id), new.item(&own.id)) {
                    (Some(old), Some(new)) => items.push(blend_item(own, old, new)),
                    (Some(_), None) if strict || !self.is_edited(own, base) => {}
                    _ => items.push(own.clone()),
                }
            }
            let fresh = new.items.iter().filter(|item| base.item(&item.id).is_none() && self.item(&item.id).is_none());
            items.extend(fresh.cloned());
            self.items = items;
        }
        for (src, text) in &new.texts {
            let old = base.texts.get(src);
            let merged = match self.texts.get(src) {
                Some(_) if old.is_some_and(|old| Arc::ptr_eq(old, text) || old == text) => continue,
                Some(own) => merge(old.map_or("", |old| old), own, text).into(),
                None => text.clone(),
            };
            self.texts.insert(src.clone(), merged);
        }
        let items = &self.items;
        self.texts.retain(|src, _| src.is_empty() || items.iter().any(|item| item.kind == Kind::Text && item.src == *src));
        self.strokes = blend_strokes(&self.strokes, &base.strokes, &new.strokes);
        self.paper = pick(&self.paper, &base.paper, &new.paper);
        self.language = pick(&self.language, &base.language, &new.language);
    }
}

impl Page {
    pub fn scene(&self) -> Scene {
        Scene {
            items: self.layout.items.clone(),
            texts: self.texts.clone(),
            strokes: self.strokes.clone(),
            paper: self.layout.background,
            language: self.language().map(String::from),
        }
    }

    pub fn show(&mut self, scene: Scene) {
        self.speak(scene.language.as_deref());
        self.layout.items = scene.items;
        self.layout.background = scene.paper;
        self.texts = scene.texts;
        self.strokes = scene.strokes;
    }

    pub fn order(&mut self) {
        self.layout.items.sort_by_key(|item| (item.id != MAIN, item.kind == Kind::Ink, item.z));
        self.layout.items.iter_mut().enumerate().for_each(|(index, item)| item.z = index as i64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(items: &[(&str, f32, &str)], strokes: &[&str]) -> Scene {
        let item = |(id, x, _): &(&str, f32, &str)| Item { id: (*id).into(), src: (*id).into(), kind: Kind::Text, x: *x, ..Item::default() };
        let texts = items.iter().map(|(id, _, text)| ((*id).into(), Arc::from(*text))).collect();
        let stroke = |id: &&str| Arc::new(Stroke { id: (*id).into(), ..Stroke::default() });
        Scene { items: items.iter().map(item).collect(), texts, strokes: Arc::new(strokes.iter().map(stroke).collect()), ..Scene::default() }
    }

    fn told(scene: &Scene) -> Vec<(&str, f32, &str)> {
        scene.items.iter().map(|item| (item.id.as_str(), item.x, &*scene.texts[&item.src])).collect()
    }

    #[test]
    fn puts_two_changes_together() {
        let base = scene(&[("a", 0., "eins"), ("b", 0., "zwei"), ("c", 0., "drei")], &["1", "2"]);
        let mine = scene(&[("a", 0., "eins!"), ("b", 5., "zwei"), ("c", 0., "drei"), ("d", 1., "neu")], &["1", "2", "3"]);
        let theirs = scene(&[("a", 9., "- eins"), ("b", 0., "zwei"), ("e", 2., "auch")], &["2", "4"]);
        let done = mine.blend(&base, &theirs);
        assert_eq!(told(&done), [("a", 9., "- eins!"), ("b", 5., "zwei"), ("d", 1., "neu"), ("e", 2., "auch")]);
        assert_eq!(done.strokes.iter().map(|stroke| stroke.id.as_str()).collect::<Vec<_>>(), ["2", "3", "4"]);
        assert!(!done.texts.contains_key("c"));
    }

    #[test]
    fn a_text_being_written_survives_its_removal() {
        let base = scene(&[("a", 0., "eins")], &[]);
        let done = scene(&[("a", 0., "eins und mehr")], &[]).blend(&base, &scene(&[], &[]));
        assert_eq!(told(&done), [("a", 0., "eins und mehr")]);
    }

    #[test]
    fn an_old_state_learns_only_what_others_did() {
        let before = scene(&[("a", 0., "abc")], &["1"]);
        let now = scene(&[("a", 0., "abcX")], &["1", "2"]);
        let next = scene(&[("a", 0., "abcXY"), ("b", 3., "da")], &["1", "2", "9"]);
        let done = before.blend(&now, &next);
        assert_eq!(told(&done), [("a", 0., "abcY"), ("b", 3., "da")]);
        assert_eq!(done.strokes.iter().map(|stroke| stroke.id.as_str()).collect::<Vec<_>>(), ["1", "9"]);
    }
}
