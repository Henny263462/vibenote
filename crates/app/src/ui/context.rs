use super::menu::{Entry, Menu};
use super::window::Main;
use crate::board::{Board, GLOWS, How, INKS, glow_of, ink_of};
use crate::book::book;
use crate::strips;
use crate::theme::colors;
use gpui::{Context, Entity, Pixels, Point};
use std::path::PathBuf;
use std::rc::Rc;
use vibenote_core::ink::Spot;
use vibenote_core::markdown::What;
use vibenote_core::vault::Form;
use vibenote_dig::Sort;
use vibenote_lang::t;

impl Main {
    pub(super) fn page_menu(&self, at: Point<Pixels>, path: &str, cx: &Context<Self>) -> Menu {
        let shelf = book(cx).read(cx);
        let form = shelf.tree.find(path).map(|node| node.form).filter(|_| !path.is_empty());
        let starred = shelf.saved.desk_now().starred.contains(&path.to_string());
        let own = || path.to_string();
        let mut entries = Vec::new();
        if matches!(form, Some(Form::Board | Form::Doc)) {
            let (open, near, sub, star, twin, copy) = (own(), own(), own(), own(), own(), own());
            entries.push(Entry::new("plus", t("Open in new tab"), move |main, window, cx| drop(main.open(&open, true, window, cx))));
            entries.push(Entry::new("twin", t("Open beside"), move |main, window, cx| drop(main.beside(&near, window, cx))));
            entries.push(Entry::new("star", if starred { t("Remove bookmark") } else { t("Add bookmark") }, move |_, _, cx| {
                book(cx).update(cx, |book, cx| book.star(&star, cx));
            }));
            entries.push(Entry::Split);
            entries.push(Entry::new("page", t("New subpage"), move |main, window, cx| {
                let folder = vibenote_core::vault::split(&sub).0.to_string();
                main.new_page(&folder, Some(&sub), true, window, cx);
            }));
            entries.push(Entry::new("copy", t("Duplicate"), move |main, window, cx| main.twin(&twin, window, cx)));
            entries.push(Entry::new("link", t("Copy link"), move |main, _, cx| {
                let name = book(cx).read(cx).index.name_for(&copy);
                crate::pocket::text(format!("[[{name}]]"), cx);
                main.say(t("Link copied"), false, cx);
            }));
            for (icon, title, deeper) in [("right", t("Indent"), true), ("left", t("Outdent"), false)] {
                let path = own();
                entries.push(Entry::new(icon, title, move |_, _, cx| {
                    book(cx).update(cx, |book, cx| book.change(cx, |vault| vault.indent(&path, deeper)));
                }));
            }
        } else {
            let (page, folder) = (own(), own());
            entries.push(Entry::new("page", t("New page"), move |main, window, cx| main.new_inside(&page, window, cx)));
            entries.push(Entry::new("folderplus", t("New section"), move |main, window, cx| main.new_folder(&folder, window, cx)));
        }
        if form.is_some() {
            let (rename, delete) = (own(), own());
            entries.push(Entry::Split);
            entries.push(Entry::new("rename", t("Rename"), move |main, window, cx| {
                main.side.update(cx, |side, cx| side.start_rename(&rename, window, cx));
            }));
            if form == Some(Form::Folder) {
                entries.push(Entry::Colors(own()));
                entries.push(Entry::Icons(own()));
            }
            let path = own();
            let base = path.as_str();
            let inside = |other: &str| other == base || other.strip_prefix(base).is_some_and(|rest| rest.starts_with('/'));
            if shelf.index.notes.values().any(|note| !note.cards.is_empty() && inside(&note.path)) {
                let path = own();
                entries.push(Entry::new("cards", t("Learn flashcards"), move |main, window, cx| main.learn(Some(path.clone()), window, cx)));
            }
            entries.push(Entry::new("print", t("Print or save as PDF"), move |main, window, cx| main.print(path.clone(), window, cx)));
            entries.push(reveal(own()));
            entries.push(Entry::Split);
            entries.push(Entry::bad("trash", t("Move to trash"), move |main, _, cx| main.delete(&delete, cx)));
        } else {
            entries.push(Entry::Split);
            entries.push(reveal(own()));
            if path.is_empty() && !self.old_pages(cx).is_empty() {
                entries.push(Entry::of("book.convert", cx));
            }
        }
        Menu::new(at, entries)
    }

    pub(super) fn board_menu(&self, at: Point<Pixels>, entity: &Entity<Board>, cx: &Context<Self>) -> Menu {
        let board = entity.read(cx);
        if let Some(fixes) = &board.fixes {
            return self.fix_menu(at, entity, fixes, cx);
        }
        let mut ids: Vec<&'static str> = Vec::new();
        if board.aimed.is_some() {
            ids.extend(["file.open", "file.reveal"]);
            if board.can_switch() {
                ids.push("file.switch");
            }
            ids.extend(["|", "file.remove"]);
            return Menu::new(at, list(&ids, cx));
        }
        if board.charted.is_some() {
            return Menu::new(at, list(&["chart.edit", "chart.text", "|", "chart.delete"], cx));
        }
        if board.picked_file().is_some() {
            ids.extend(["file.open", "file.reveal", "|"]);
        }
        let writing = board.is_writing();
        let picked = !board.picked.is_empty();
        let some = board.edit.as_ref().is_some_and(|edit| !edit.buffer.range().is_empty());
        if board.sound_here().is_some() {
            ids.extend(["sound.here", "|"]);
        }
        if some || picked {
            ids.extend(["edit.cut", "edit.copy"]);
        }
        ids.push("edit.paste");
        if !board.picked.strokes.is_empty() {
            ids.extend(["|", "pick.read", "pick.read.copy", "|"]);
        }
        if picked {
            ids.extend(["edit.twin", "|", "pick.front", "pick.back", "pick.lock", "|", "edit.delete"]);
        } else if writing && board.in_table() {
            return self.table_menu(at, entity, ids, cx);
        } else if some {
            ids.extend(["|", "text.bold", "text.italic", "text.link", "text.clear", "|"]);
            let mut entries = list(&ids, cx);
            entries.extend(self.tints(entity, cx));
            return Menu::new(at, entries);
        } else {
            ids.extend([
                "edit.paste.plain",
                "|",
                "task.date",
                "insert.file",
                "insert.table",
                "insert.math",
                "insert.code",
                "insert.callout",
                "page.template",
            ]);
            if board.page.layout.items.iter().any(|item| item.locked) {
                ids.extend(["|", "pick.unlock"]);
            }
        }
        Menu::new(at, list(&ids, cx))
    }

    fn tints(&self, entity: &Entity<Board>, cx: &Context<Self>) -> Vec<Entry> {
        let c = colors(cx);
        let row = |what: What, list: &'static [&'static str]| {
            let dot = |color: &'static str| {
                let board = entity.clone();
                let act: super::menu::Act = Rc::new(move |main, _, cx| {
                    main.menu = None;
                    board.update(cx, |board, cx| board.tint(what, color, cx));
                });
                (if what == What::Color { ink_of(color, &c) } else { glow_of(color, &c) }.into(), false, act)
            };
            Entry::Dots(list.iter().take(9).map(|color| dot(color)).collect())
        };
        vec![Entry::Note(t("Text color").into()), row(What::Color, INKS), Entry::Note(t("Marker").into()), row(What::Mark, GLOWS)]
    }

    pub(super) fn file_menu(&self, at: Point<Pixels>, board: &Entity<Board>, paths: &[PathBuf], spot: Option<Spot>) -> Menu {
        let mut entries = Vec::new();
        let names: Vec<_> = paths.iter().map(|path| path.to_string_lossy().into_owned()).collect();
        let grids = names.iter().all(|name| matches!(vibenote_dig::sort_of(name), Sort::Cells | Sort::Plain));
        let show = if grids { ("table", t("Show as a table in the text")) } else { ("eye", t("Show the pages in the text")) };
        let mut ways = vec![(show.0, show.1, How::Show), ("clip", t("Attach as a file"), How::Attach)];
        if names.iter().any(|name| vibenote_dig::is_paged(name) && vibenote_dig::can_show(name)) {
            ways.insert(1, ("pen", t("Place all pages to write on"), How::Pages));
        }
        for (icon, title, how) in ways {
            let (board, paths) = (board.clone(), paths.to_vec());
            entries.push(Entry::new(icon, title, move |_, _, cx| {
                board.update(cx, |board, cx| board.add_as(paths.clone(), spot, how, cx));
            }));
        }
        Menu::new(at, entries)
    }

    pub(super) fn strip_menu(&self, at: Point<Pixels>, strip: &'static str, cx: &Context<Self>) -> Menu {
        let saved = &book(cx).read(cx).saved;
        let again = move |main: &mut Self, cx: &mut Context<Self>| main.menu = Some(main.strip_menu(at, strip, cx));
        let mut entries: Vec<Entry> = Vec::new();
        for item in strips::items(strip) {
            let (icon, title) = strips::face(item.0);
            entries.push(if item.0 == strips::SPLIT {
                Entry::Split
            } else {
                Entry::Check {
                    icon,
                    title: title.into(),
                    on: strips::shown(saved, strip, &item),
                    act: Rc::new(move |main, _, cx| {
                        book(cx).update(cx, |book, cx| book.set(cx, |saved| strips::flip(saved, strip, item.0)));
                        again(main, cx);
                    }),
                }
            });
        }
        entries.push(Entry::Split);
        entries.push(Entry::new("restore", t("Restore defaults"), move |_, _, cx| {
            book(cx).update(cx, |book, cx| book.set(cx, |saved| strips::reset(saved, strip)));
        }));
        Menu::new(at, entries)
    }

    pub(super) fn rest_menu(&self, at: Point<Pixels>, board: &Entity<Board>, ids: &[&'static str], cx: &Context<Self>) -> Menu {
        let mut entries = Vec::new();
        for id in ids.iter().copied() {
            match id {
                strips::SPLIT => entries.push(Entry::Split),
                strips::PENS => entries.push(Entry::of("tool.pen", cx)),
                strips::FORMS => entries.extend(list(&["tool.line", "tool.arrow", "tool.rect", "tool.ellipse", "tool.triangle"], cx)),
                strips::STYLE => entries.extend(list(&["text.plain", "text.h1", "text.h2", "text.h3", "text.h4"], cx)),
                strips::FORMAT | strips::COLOR | strips::SPREAD | strips::DIAGRAM => {
                    let (board, (icon, title)) = (board.clone(), strips::face(id));
                    entries.push(Entry::keyed(icon, title, "›", move |main, _, cx| main.menu = Some(main.style_menu(at, &board, id, cx))));
                }
                _ => entries.push(Entry::of(id, cx)),
            }
        }
        Menu::new(at, entries)
    }

    pub(super) fn more_menu(&self, at: Point<Pixels>, cx: &Context<Self>) -> Menu {
        let old = self.board().is_some_and(|board| !board.read(cx).is_doc());
        let mut ids = vec!["page.rename", "page.twin", "page.star", "page.link", "|"];
        ids.extend(["paper.plain", "paper.dots", "paper.grid", "paper.lines"]);
        if old {
            ids.extend(["|", "page.free"]);
        }
        ids.extend(["|", "page.template", "page.history", "page.print", "page.markdown", "page.html", "page.reveal", "|", "page.delete"]);
        Menu::new(at, list(&ids, cx))
    }
}

pub(super) fn list(ids: &[&'static str], cx: &Context<Main>) -> Vec<Entry> {
    ids.iter().map(|id| if *id == "|" { Entry::Split } else { Entry::of(id, cx) }).collect()
}

fn reveal(path: String) -> Entry {
    Entry::new("folder", t("Show in Explorer"), move |_, _, cx| {
        if let Some(vault) = book(cx).read(cx).vault.clone() {
            cx.reveal_path(&vault.at(&path));
        }
    })
}
