use super::leaf::{LANGUAGE, Lay, lay};
use super::tag::Tag;
use super::{Page, Scene};
use crate::model::{Kind, Layout};
use crate::vault::Vault;
use anyhow::Result;
use std::collections::HashMap;
use std::ops::Range;

const FRONT: [&str; 3] = ["left: ", "top: ", "width: "];

#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    pub start: usize,
    pub gone: usize,
    pub text: String,
}

fn rows(text: &str) -> HashMap<String, Range<usize>> {
    let (mut out, mut twice) = (HashMap::new(), Vec::new());
    let (mut at, mut front) = (0, text.starts_with("---\n"));
    for line in text.split_inclusive('\n') {
        let place = at..at + line.len();
        let bare = line.trim_end_matches('\n');
        let key = if front {
            FRONT.iter().find(|key| line.starts_with(**key)).map(|key| key.to_string())
        } else {
            Tag::read(bare).filter(|tag| !tag.id.is_empty()).map(|tag| format!("#{}", tag.id))
        };
        front &= at == 0 || bare != "---";
        at = place.end;
        if let Some(key) = key
            && out.insert(key.clone(), place).is_some()
        {
            twice.push(key);
        }
    }
    out.retain(|key, _| !twice.contains(key));
    out
}

pub fn swaps(old: &str, new: &str) -> Vec<Swap> {
    let after = rows(new);
    let mut out: Vec<Swap> = rows(old)
        .into_iter()
        .filter_map(|(key, place)| {
            let text = &new[after.get(&key)?.clone()];
            let gone = &old[place.clone()];
            (text != gone).then(|| Swap { start: old[..place.start].chars().count(), gone: gone.chars().count(), text: text.into() })
        })
        .collect();
    out.sort_by_key(|swap| std::cmp::Reverse(swap.start));
    out
}

impl Page {
    pub fn draft(raw: &str) -> Scene {
        let Lay { items, texts, front } = lay(raw);
        Scene { items, texts, paper: front.paper, language: front.language, ..Scene::default() }
    }

    pub fn settle(&mut self, raw: &str) {
        self.texts = self.live_texts();
        self.disk.raw = raw.into();
        self.disk.texts = self.texts.clone();
        self.disk.strokes = self.strokes.clone();
        self.disk.layout = Some(self.layout.clone());
    }

    pub fn meet(&mut self, raw: &str, scene: &Scene) {
        self.disk.raw = raw.into();
        self.disk.texts = scene.texts.clone();
        self.disk.strokes = scene.strokes.clone();
        self.disk.inks = scene.items.iter().filter(|item| item.kind == Kind::Ink).map(|item| item.src.clone()).collect();
        let mut layout = Layout { items: scene.items.clone(), background: scene.paper, ..self.layout.clone() };
        match &scene.language {
            Some(language) => drop(layout.rest.insert(LANGUAGE.into(), language.clone().into())),
            None => drop(layout.rest.remove(LANGUAGE)),
        }
        self.disk.layout = Some(layout);
    }

    pub fn save_strokes(&mut self, vault: &Vault) -> Result<()> {
        self.save_svg(vault)
    }

    pub fn known(&self) -> Scene {
        let mut scene = Self::draft(&self.disk.raw);
        scene.strokes = self.disk.strokes.clone();
        scene
    }

    pub fn revert(&mut self) {
        if let Some(layout) = self.disk.layout.clone() {
            self.layout = layout;
        }
        self.texts = self.disk.texts.clone();
        self.strokes = self.disk.strokes.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_box_lines_are_swapped() {
        let page = |left: &str, wide: &str, more: &str| {
            format!("---\nleft: 5\nwidth: {wide}\n---\nä width: 1\n\n<div id=\"b1\" style=\"left: {left}px; top: 0px\">\n\nText{more}\n\n</div>\n")
        };
        let (old, new) = (page("120", "300", ""), page("130", "310", "!"));
        let mut done: Vec<char> = old.chars().collect();
        let all = swaps(&old, &new);
        assert_eq!(all.len(), 2);
        assert!(all[0].start > all[1].start);
        for swap in all {
            done.splice(swap.start..swap.start + swap.gone, swap.text.chars());
        }
        assert_eq!(done.into_iter().collect::<String>(), page("130", "310", ""));
        assert!(swaps(&new, &new).is_empty());
    }

    #[test]
    fn two_moves_at_once_leave_one_box() {
        let page = "A\n\n<div id=\"b1\" style=\"left: 130px; top: 0px\">\n<div id=\"b1\" style=\"left: 140px; top: 0px\">\n\nText\n\n</div>\n";
        let scene = Page::draft(page);
        assert_eq!((scene.items.len(), scene.items[1].x, &*scene.texts["b1"], &*scene.texts[""]), (2, 140., "Text", "A"));
    }

    #[test]
    fn repairs_numbers_written_by_two() {
        let page = "<div id=\"b1\" style=\"left: 130140px; top: -120130.5px; width: 320320px; height: 0px\">\n\nText\n\n</div>\n";
        let item = Page::draft(page).items.remove(0);
        assert_eq!((item.x, item.y, item.w, item.h), (130., -120., Some(320.), None));
    }

    #[test]
    fn two_new_heads_become_one() {
        let scene = Page::draft("---\nwidth: 610\n---\n---\nwidth: 600\nleft: 5\n---\n# Titel\n\n---\nText");
        assert_eq!((scene.items[0].w, scene.items[0].x, &*scene.texts[""]), (Some(600.), 5., "# Titel\n\n---\nText"));
        let scene = Page::draft("---\nwidth: 610\n---\n---\nwidth: 600\nnotiz: 5\n---\nText");
        assert_eq!(&*scene.texts[""], "---\nwidth: 600\nnotiz: 5\n---\nText");
    }

    #[test]
    fn the_same_drawing_counts_once() {
        let ink = |id: &str| format!("<div id=\"{id}\" class=\"ink\" style=\"left: 5px; top: 0px\">\n\n![[Files/A.svg]]\n\n</div>\n\n");
        let scene = Page::draft(&format!("Text\n\n{}{}", ink("ink"), ink("b1b1")));
        assert_eq!(scene.items.iter().map(|item| &*item.id).collect::<Vec<_>>(), ["doc", "ink"]);
    }
}
