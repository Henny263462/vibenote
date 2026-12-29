use super::tasks::Tasks;
use super::when::When;
use super::window::{Main, Tab};
use super::{Ask, Chore};
use crate::board::Board;
use crate::book::book;
use gpui::{Context, Entity, Window, prelude::*};
use vibenote_core::page::Page;
use vibenote_core::tasks::Plan;
use vibenote_core::text::Buffer;
use vibenote_core::vault::Form;
use vibenote_lang::t;

impl Main {
    pub(super) fn when(&mut self, chore: Chore, plan: Plan, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| When::new(chore, plan, window, cx));
        self.lay_over(view, window, cx);
    }

    fn board_of(&self, path: &str, cx: &Context<Self>) -> Option<Entity<Board>> {
        self.tabs.iter().find_map(|tab| match tab {
            Tab::Page(board, _) if board.read(cx).page.path == path => Some(board.clone()),
            _ => None,
        })
    }

    pub(super) fn amend(&mut self, chore: &Chore, cx: &mut Context<Self>, change: impl FnOnce(&mut Buffer, usize) -> bool) {
        let mut found = false;
        let work = |buffer: &mut Buffer| {
            let at = match &chore.text {
                Some(text) => buffer.find_task(chore.at, text),
                None => Some(chore.at),
            };
            found = at.is_some();
            at.is_some_and(|at| change(buffer, at))
        };
        if let Some(board) = self.board_of(&chore.path, cx) {
            board.update(cx, |board, cx| {
                board.change_src(&chore.src, cx, work);
                board.save(cx);
            });
        } else {
            book(cx).update(cx, |book, cx| {
                book.change(cx, |vault| {
                    let mut page = Page::load(vault, &chore.path)?;
                    let mut buffer = Buffer::new(page.texts.get(&chore.src).map(|text| text.to_string()).unwrap_or_default());
                    if work(&mut buffer) {
                        page.texts.insert(chore.src.clone(), buffer.text.into());
                        page.save(vault)?;
                    }
                    Ok(())
                })
            });
        }
        if !found {
            self.say(t("This task has changed in the meantime"), true, cx);
        }
    }

    pub(super) fn note_task(&mut self, text: &str, cx: &mut Context<Self>) {
        let name = t("Tasks");
        let tree = book(cx).read(cx).tree.clone();
        let known = [format!("{name}.md"), name.to_string()].into_iter().find(|path| tree.find(path).is_some_and(|node| node.form != Form::Folder));
        let path = known.or_else(|| book(cx).update(cx, |book, cx| book.change(cx, |vault| vault.new_page("", name, Form::Doc, None, false))));
        let Some(path) = path else { return };
        let row = format!("- [ ] {text}");
        match self.board_of(&path, cx) {
            Some(board) => board.update(cx, |board, cx| board.append(&row, cx)),
            None => drop(book(cx).update(cx, |book, cx| {
                book.change(cx, |vault| {
                    let mut page = Page::load(vault, &path)?;
                    page.append(&row);
                    page.save(vault)
                })
            })),
        }
    }

    pub(super) fn answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(link) = book(cx).update(cx, |book, _| book.call.take()) else { return };
        window.activate_window();
        self.shut_over(window, cx);
        if link.page.is_empty() {
            return self.tasks(window, cx);
        }
        let Some(board) = self.open(&link.page, true, window, cx) else { return };
        board.update(cx, |board, cx| {
            let at = board.page.texts.get(&link.src).and_then(|text| Buffer::new(text.to_string()).find_task(link.at, &link.text));
            if let Some(at) = at {
                board.go_to(&link.src, at, cx);
            }
        });
    }

    pub(super) fn tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = match self.tabs.iter().position(|tab| matches!(tab, Tab::Tasks(..))) {
            Some(index) => index,
            None => {
                let view = cx.new(|cx| Tasks::new(window, cx));
                let watch = cx.subscribe_in(&view, window, |main, _, ask: &Ask, window, cx| main.ask(ask, window, cx));
                self.tabs.push(Tab::Tasks(view, watch));
                self.tabs.len() - 1
            }
        };
        self.show(Some(index), window, cx);
        self.save_boards(cx);
    }
}
