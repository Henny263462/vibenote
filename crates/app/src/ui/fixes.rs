use super::SPELLING;
use super::context::list;
use super::menu::{Entry, Menu};
use super::window::Main;
use crate::board::{Board, Fixes};
use crate::book::book;
use crate::saved::Spelling;
use crate::speller::{learn, speller};
use gpui::{Context, Entity, Pixels, Point};
use std::rc::Rc;
use vibenote_lang::{t, tf};
use vibenote_spell::{Kind, NONE, best, name};

fn off(change: fn(&mut Spelling)) -> Entry {
    Entry::new("x", t("Turn this hint off"), move |_, _, cx| book(cx).update(cx, |book, cx| book.set(cx, |saved| change(&mut saved.spelling))))
}

impl Main {
    pub(super) fn fix_menu(&self, at: Point<Pixels>, board: &Entity<Board>, fixes: &Fixes, cx: &Context<Self>) -> Menu {
        let kind = fixes.slip.kind;
        let mut entries: Vec<Entry> = Vec::new();
        for new in &fixes.list {
            let title = match kind {
                Kind::Double => tf("Only one “{}”", &[new]),
                Kind::Space => t("Only one space").into(),
                Kind::Word | Kind::Capital => new.clone(),
            };
            let (board, new) = (board.clone(), new.clone());
            entries.push(Entry::new("check", &title, move |_, _, cx| board.update(cx, |board, cx| board.mend(&new, cx))));
        }
        if entries.is_empty() {
            entries.push(Entry::Note(tf("No suggestion for “{}”", &[&fixes.word])));
        }
        entries.push(Entry::Split);
        match kind {
            Kind::Word => {
                let word = fixes.word.clone();
                entries.push(Entry::new("book", t("Add to the dictionary"), move |_, _, cx| learn(&word, cx)));
                entries.push(Entry::keyed("language", t("Language of the page"), "›", move |main, _, cx| main.menu = main.language_menu(at, cx)));
            }
            Kind::Double => entries.push(off(|spelling| spelling.doubles = false)),
            Kind::Space => entries.push(off(|spelling| spelling.spaces = false)),
            Kind::Capital => entries.push(off(|spelling| spelling.capitals = false)),
        }
        entries.extend(list(&["|", "spell.next", "|", "edit.cut", "edit.copy", "edit.paste"], cx));
        let mut menu = Menu::new(at, entries);
        if fixes.keyed {
            menu.step(true);
        }
        menu
    }

    pub(super) fn language_menu(&self, at: Point<Pixels>, cx: &Context<Self>) -> Option<Menu> {
        let board = self.board()?;
        let page = board.read(cx).page.language().map(String::from);
        let codes: Vec<String> = speller(cx).read(cx).languages().into_iter().map(String::from).collect();
        let now = page.as_deref().filter(|code| *code != NONE).map(|code| best(codes.iter().map(String::as_str), code).unwrap_or(code).to_string());
        let choice = |icon, title: String, on, code: Option<String>| {
            let board = board.clone();
            let act = Rc::new(move |main: &mut Self, _: &mut gpui::Window, cx: &mut Context<Self>| {
                main.menu = None;
                board.update(cx, |board, cx| board.speak(code.as_deref(), cx));
            });
            Entry::Check { icon, title, on, act }
        };
        let mut entries = vec![choice("sync", t("Find out by itself").into(), page.is_none(), None), Entry::Split];
        entries.extend(codes.iter().map(|code| choice("language", name(code), now.as_ref() == Some(code), Some(code.clone()))));
        entries.push(Entry::Split);
        entries.push(choice("x", t("Do not check this page").into(), page.as_deref() == Some(NONE), Some(NONE.into())));
        entries.push(Entry::new("gear", t("More languages …"), |main, window, cx| main.settings(SPELLING, window, cx)));
        Some(Menu::new(at, entries))
    }
}
