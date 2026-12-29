use super::window::{Main, Tab};
use crate::board::Place;
use crate::book::book;
use gpui::{Context, Window};
use vibenote_core::page::{DOC_WIDTH, Page};
use vibenote_core::templates;
use vibenote_core::vault::{Form, split};

impl Main {
    pub(super) fn new_page(&mut self, folder: &str, after: Option<&str>, deeper: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.make("Neue Seite", folder, after, deeper, true, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn make(
        &mut self,
        name: &str,
        folder: &str,
        after: Option<&str>,
        deeper: bool,
        title: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paper = book(cx).read(cx).saved.paper;
        let made = book(cx).update(cx, |book, cx| {
            book.change(cx, |vault| {
                let path = vault.new_page(folder, name, Form::Board, after, deeper)?;
                let mut page = Page::load(vault, &path)?;
                page.layout.background = paper;
                page.save(vault)?;
                Ok(path)
            })
        });
        let Some(board) = made.and_then(|path| self.open(&path, true, window, cx)) else { return };
        board.update(cx, |board, cx| {
            if title {
                board.start(Place::Title, 0, cx);
                board.alter(false, cx, |buffer| buffer.select_all());
            } else {
                board.begin_text(cx);
            }
        });
    }

    pub(super) fn new_folder(&mut self, parent: &str, window: &mut Window, cx: &mut Context<Self>) {
        let made = book(cx).update(cx, |book, cx| {
            book.set(cx, |saved| saved.side = true);
            book.change(cx, |vault| vault.new_folder(parent, "Neuer Abschnitt", None))
        });
        if let Some(path) = made {
            self.side.update(cx, |side, cx| side.start_rename(&path, window, cx));
        }
    }

    pub(super) fn create(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = name.split(['#', '|']).next().unwrap_or(name).trim();
        let (folder, title) = split(name);
        let folder = if folder.is_empty() { self.folder(cx) } else { folder.to_string() };
        let known = book(cx).read(cx).tree.find(&folder).is_some_and(|node| node.form == Form::Folder);
        self.make(title, if known { &folder } else { "" }, None, false, false, window, cx);
    }

    pub(super) fn today(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let made = book(cx).update(cx, |book, cx| book.change(cx, |vault| templates::today(vault, &vibenote_core::now())));
        if let Some(path) = made {
            self.open(&path, false, window, cx);
        }
    }

    pub(super) fn template(&mut self, template: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board() else { return };
        let path = board.read(cx).page.path.clone();
        board.update(cx, |board, cx| {
            board.finish(cx);
            board.save(cx);
        });
        let empty = board.read(cx).page.plain().trim().is_empty() && board.read(cx).page.strokes.is_empty();
        if empty {
            book(cx).update(cx, |book, cx| book.change(cx, |vault| templates::apply(vault, template, &path, &vibenote_core::now())));
            board.update(cx, |board, cx| board.refresh(cx));
        } else {
            let vault = board.read(cx).vault.clone();
            if let Ok(page) = Page::load(&vault, template) {
                let text = templates::fill(&page.plain(), vibenote_core::vault::title(&path), &vibenote_core::now());
                board.update(cx, |board, cx| board.alter_or_start(cx, |buffer| buffer.paste(&text)));
            }
        }
        let focus = board.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    pub(super) fn rename(&mut self, path: &str, name: &str, cx: &mut Context<Self>) {
        self.save_boards(cx);
        book(cx).update(cx, |book, cx| book.shift(path, cx, |vault| vault.rename(path, name)));
    }

    pub(super) fn place(&mut self, path: &str, folder: &str, before: Option<&str>, cx: &mut Context<Self>) {
        self.save_boards(cx);
        book(cx).update(cx, |book, cx| book.shift(path, cx, |vault| vault.place(path, folder, before)));
    }

    pub(super) fn save_boards(&mut self, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            if let Tab::Page(board, _) = tab {
                board.update(cx, |board, cx| board.save(cx));
            }
        }
    }

    pub(super) fn twin(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.save_boards(cx);
        if let Some(new) = book(cx).update(cx, |book, cx| book.change(cx, |vault| vault.duplicate(path))) {
            self.open(&new, true, window, cx);
        }
    }

    pub(super) fn delete(&mut self, path: &str, cx: &mut Context<Self>) {
        self.save_boards(cx);
        let path = path.to_string();
        book(cx).update(cx, |book, cx| book.delete(&path, cx));
        self.say(format!("„{}“ liegt jetzt im Papierkorb", vibenote_core::vault::title(&path)), false, cx);
    }

    pub(super) fn tick(&mut self, path: &str, src: &str, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.tabs.iter().find_map(|tab| match tab {
            Tab::Page(board, _) if board.read(cx).page.path == path => Some(board.clone()),
            _ => None,
        });
        if let Some(board) = open {
            board.update(cx, |board, cx| board.tick_at(src, offset, cx));
            return;
        }
        let done = book(cx).update(cx, |book, cx| {
            book.change(cx, |vault| {
                let mut page = Page::load(vault, path)?;
                if let Some(text) = page.texts.get(src) {
                    let mut buffer = vibenote_core::text::Buffer::new(text.to_string());
                    if buffer.tick(offset) {
                        page.texts.insert(src.into(), buffer.text.into());
                        page.save(vault)?;
                    }
                }
                Ok(())
            })
        });
        if done.is_none() {
            window.refresh();
        }
    }

    pub(super) fn free(&mut self, here: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board().filter(|board| board.read(cx).is_doc()) else { return self.say("Das ist schon eine freie Seite.", false, cx) };
        board.update(cx, |board, cx| {
            board.finish(cx);
            board.save(cx);
        });
        let (text, folder, name) = (board.read(cx).page.plain(), split(here).0.to_string(), vibenote_core::vault::title(here).to_string());
        let made = book(cx).update(cx, |book, cx| {
            book.change(cx, |vault| {
                let path = vault.new_page(&folder, &name, Form::Board, None, false)?;
                let mut page = Page::load(vault, &path)?;
                let id = page.add_text(&text, 0., 0.);
                if let Some(item) = page.item_mut(&id) {
                    item.w = Some(DOC_WIDTH);
                }
                page.save(vault)?;
                Ok(path)
            })
        });
        if let Some(path) = made {
            self.delete(here, cx);
            self.open(&path, true, window, cx);
        }
    }

    pub(super) fn new_inside(&mut self, folder: &str, window: &mut Window, cx: &mut Context<Self>) {
        let folder = if book(cx).read(cx).tree.find(folder).is_some_and(|node| node.form == Form::Folder) {
            folder.to_string()
        } else {
            split(folder).0.into()
        };
        self.new_page(&folder, None, false, window, cx);
    }
}
