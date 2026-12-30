use super::Ask;
use super::graph::Net;
use super::history::History;
use super::palette::Palette;
use super::window::{Main, Tab};
use crate::board::Place;
use crate::book::book;
use crate::saved::Look;
use crate::theme;
use gpui::{Context, Window, prelude::*};
use std::path::PathBuf;
use vibenote_core::markdown::Target;
use vibenote_core::vault::split;
use vibenote_core::{export, templates};
use vibenote_lang::{t, tf};

impl Main {
    pub(super) fn ask(&mut self, ask: &Ask, window: &mut Window, cx: &mut Context<Self>) {
        match ask.clone() {
            Ask::Open(path, fresh) => drop(self.open(&path, fresh, window, cx)),
            Ask::Spot(path, src, offset, fresh) => {
                if let Some(board) = self.open(&path, fresh, window, cx) {
                    board.update(cx, |board, cx| board.go_to(&src, offset, cx));
                }
            }
            Ask::File(path) => {
                if let Some(vault) = book(cx).read(cx).vault.clone() {
                    crate::board::launch(&vault.at(&path), cx);
                }
            }
            Ask::Tick(chore) => self.amend(&chore, cx, |buffer, at| buffer.tick(at)),
            Ask::When(chore, plan) => self.when(chore, plan, window, cx),
            Ask::Plan(chore, plan) => self.amend(&chore, cx, |buffer, at| buffer.plan(at, &plan)),
            Ask::Task(text) => self.note_task(&text, cx),
            Ask::Filters(at) => self.menu = Some(self.filter_menu(at)),
            Ask::Run(id) => self.run(id, window, cx),
            Ask::Menu(at, path) => self.menu = Some(self.page_menu(at, &path, cx)),
            Ask::Seek(query) => {
                book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.side = true));
                self.side.update(cx, |side, cx| side.seek(&query, window, cx));
            }
            Ask::Create(name) => self.create(&name, window, cx),
            Ask::Template(path) => self.template(&path, window, cx),
            Ask::Rename(path, name) => self.rename(&path, &name, cx),
            Ask::Place(path, folder, before) => self.place(&path, &folder, before.as_deref(), cx),
            Ask::Say(text, bad) => self.say(text, bad, cx),
            Ask::Focus => self.refocus(window, cx),
            Ask::Close => self.shut_over(window, cx),
        }
        cx.notify();
    }

    fn here(&self, cx: &Context<Self>) -> Option<String> {
        self.board().map(|board| board.read(cx).page.path.clone())
    }

    pub(super) fn folder(&self, cx: &Context<Self>) -> String {
        let here = self.here(cx).map(|path| split(&path).0.to_string()).unwrap_or_default();
        if vibenote_lang::every(templates::FOLDER).any(|name| name == here) { String::new() } else { here }
    }

    pub(super) fn run(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "app.commands" => self.palette(Palette::commands, window, cx),
            "app.open" => self.palette(Palette::pages, window, cx),
            "app.book" => self.palette(Palette::books, window, cx),
            "app.search" => {
                book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.side = true));
                self.side.update(cx, |side, cx| side.focus_search(window, cx));
            }
            "app.settings" => self.settings(0, window, cx),
            "book.share" => self.people(window, cx),
            "app.sync" => self.settings(super::SYNC, window, cx),
            "app.update" => self.show_updates(window, cx),
            "app.restart" => self.restart(window, cx),
            "app.import" => self.import(window, cx),
            "app.trash" => self.trash(window, cx),
            "app.side" => book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.side = !saved.side)),
            "app.look" => {
                let look = if theme::colors(cx).dark { Look::Light } else { Look::Dark };
                book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.look = look));
                theme::apply(window, cx);
            }
            "cards.learn" => self.learn(None, window, cx),
            "cards.page" => self.learn(self.here(cx), window, cx),
            "app.graph" => self.net(window, cx),
            "app.tasks" => self.tasks(window, cx),
            "spell.language" => self.menu = self.language_menu(window.mouse_position(), cx),
            "view.twin" => self.flip_pair(window, cx),
            "view.other" => self.hop(window, cx),
            "view.full" => crate::ui::stage::flip(window),
            "view.present" | "view.present.here" => self.present(id.ends_with("here"), window, cx),
            "view.end" => self.end_present(window, cx),
            "page.new" => {
                let folder = self.folder(cx);
                self.new_page(&folder, None, false, window, cx);
            }
            "page.sub" => {
                if let Some(here) = self.here(cx) {
                    self.new_page(split(&here).0, Some(&here), true, window, cx);
                }
            }
            "book.convert" => {
                let old = self.old_pages(cx);
                if old.is_empty() {
                    self.say(t("All pages already are Markdown files"), false, cx);
                }
                self.convert(&old, cx);
            }
            "page.folder" => self.new_folder("", window, cx),
            "page.template" => self.palette(Palette::templates, window, cx),
            "page.random" => {
                let pages: Vec<String> = book(cx).read(cx).tree.pages().into_iter().map(|page| page.path.clone()).collect();
                let pick = vibenote_core::now().timestamp().as_microsecond() as usize % pages.len().max(1);
                if let Some(path) = pages.get(pick) {
                    self.open(path, false, window, cx);
                }
            }
            "tab.close" => {
                if let Some(index) = self.active {
                    self.close(index, window, cx);
                }
            }
            "tab.back" => {
                if let Some(path) = self.shut.pop() {
                    self.open(&path, true, window, cx);
                }
            }
            "tab.next" | "tab.last" if !self.tabs.is_empty() => {
                let (now, count) = (self.active.unwrap_or(0), self.tabs.len());
                self.show(Some(if id == "tab.next" { (now + 1) % count } else { (now + count - 1) % count }), window, cx);
            }
            "go.back" if self.step > 0 => self.travel(self.step - 1, window, cx),
            "go.on" if self.step + 1 < self.trail.len() => self.travel(self.step + 1, window, cx),
            "go.link" => {
                if let Some(target) = self.board().and_then(|board| board.read(cx).follow_here()) {
                    self.follow(target, false, window, cx);
                }
            }
            _ => match self.here(cx) {
                Some(here) if id.starts_with("page.") => self.run_page(id, &here, window, cx),
                _ => {
                    if let Some(board) = self.board() {
                        board.update(cx, |board, cx| board.run(id, window, cx));
                    }
                }
            },
        }
        cx.notify();
    }

    fn run_page(&mut self, id: &str, here: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board() else { return };
        match id {
            "page.rename" => board.update(cx, |board, cx| {
                let end = board.page.layout.title.len();
                board.start(Place::Title, end, cx);
                board.alter(false, cx, |buffer| buffer.select_all());
            }),
            "page.twin" => self.twin(here, window, cx),
            "page.star" => book(cx).update(cx, |book, cx| book.star(here, cx)),
            "page.delete" => self.delete(here, cx),
            "page.history" => {
                let view = cx.new(|cx| History::new(board, cx));
                window.focus(&self.focus, cx);
                self.lay_over(view, window, cx);
            }
            "page.markdown" => {
                let text = board.read(cx).page.plain();
                crate::pocket::text(text, cx);
                self.say(t("Page copied as Markdown"), false, cx);
            }
            "page.link" => {
                let name = book(cx).read(cx).index.name_for(here);
                crate::pocket::text(format!("[[{name}]]"), cx);
                self.say(t("Link copied"), false, cx);
            }
            "page.reveal" => cx.reveal_path(&board.read(cx).vault.at(here)),
            "page.html" => self.export(cx),
            "page.print" => self.print(here.to_string(), window, cx),
            "page.free" => self.convert(&[here.to_string()], cx),
            _ => {}
        }
    }

    fn travel(&mut self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        let path = self.trail[step].clone();
        self.open(&path, false, window, cx);
    }

    pub(super) fn follow(&mut self, target: Target, fresh: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.here(cx) else { return };
        match target {
            Target::Url(url) if url.contains("://") || url.starts_with("mailto:") => {
                if ["http://", "https://", "mailto:"].iter().any(|front| url.starts_with(front)) {
                    cx.open_url(&url);
                }
            }
            Target::Tag(tag) => self.ask(&Ask::Seek(format!("tag:{}", tag.trim_start_matches('#'))), window, cx),
            Target::Note(name) => self.note(&name, cx),
            Target::Math(_) => {}
            Target::Page(name) | Target::Embed(name) | Target::Url(name) => {
                let (page, part) = name.split_once('#').map_or((name.as_str(), None), |(page, part)| (page, Some(part.to_string())));
                let found =
                    if page.is_empty() { Some(here.clone()) } else { book(cx).read(cx).index.resolve(page, &here).map(|note| note.path.clone()) };
                if let Some(path) = found {
                    let title = book(cx).read(cx).index.notes.get(&path).and_then(|note| {
                        let part = part.as_ref()?.to_lowercase();
                        note.titles.iter().find(|title| title.text.to_lowercase() == part).map(|title| (title.src.clone(), title.offset))
                    });
                    if let Some(board) = self.open(&path, fresh, window, cx)
                        && let Some((src, offset)) = title
                    {
                        board.update(cx, |board, cx| board.go_to(&src, offset, cx));
                    }
                    return;
                }
                let index = book(cx).read(cx).index.clone();
                let file = self.board().map(|board| index.asset(&board.read(cx).vault, &board.read(cx).page, page));
                match file.filter(|file| file.is_file()) {
                    Some(file) => crate::board::launch(&file, cx),
                    None => self.create(&name, window, cx),
                }
            }
        }
    }

    fn note(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(board) = self.board() else { return };
        let found = board.read(cx).page.layout.items.iter().find_map(|item| {
            let text = board.read(cx).page.text(item)?;
            text.find(&format!("[^{name}]:")).map(|at| (item.src.clone(), at))
        });
        if let Some((src, at)) = found {
            board.update(cx, |board, cx| board.go_to(&src, at, cx));
        }
    }

    fn net(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = match self.tabs.iter().position(|tab| matches!(tab, Tab::Net(..))) {
            Some(index) => index,
            None => {
                let net = cx.new(Net::new);
                let watch = cx.subscribe_in(&net, window, |main, _, ask: &Ask, window, cx| main.ask(ask, window, cx));
                self.tabs.push(Tab::Net(net, watch));
                self.tabs.len() - 1
            }
        };
        self.show(Some(index), window, cx);
    }

    fn export(&mut self, cx: &mut Context<Self>) {
        let Some(board) = self.board() else { return };
        board.update(cx, |board, cx| board.save(cx));
        let (page, vault) = (board.read(cx).page.clone(), board.read(cx).vault.clone());
        let name = format!("{}.html", page.layout.title);
        let start = dirs::document_dir().unwrap_or_default();
        let asked = cx.prompt_for_new_path(&start, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = asked.await else { return };
            let path: PathBuf = if path.extension().is_some() { path } else { path.with_extension("html") };
            let done = vibenote_core::files::write(&path, export::to_html(&vault, &page).as_bytes());
            let _ = this.update(cx, |main, cx| match done {
                Ok(()) => main.say(tf("Exported to {}", &[&path.display()]), false, cx),
                Err(error) => main.say(tf("Export failed: {}", &[&format!("{error:#}")]), true, cx),
            });
        })
        .detach();
    }
}
