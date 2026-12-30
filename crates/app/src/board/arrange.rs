use super::{Board, Laid, Place};
use crate::pictures::Pictures;
use crate::sheet::{Cast, Desk, Mode, Shapes, Sheet, lay, lay_plain};
use crate::theme::{Colors, colors};
use gpui::{Bounds, Context, Pixels, Window, px};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use vibenote_core::index::Index;
use vibenote_core::markdown::plain;
use vibenote_core::model::Kind;
use vibenote_core::page::Page;
use vibenote_core::vault::Vault;

const ROOM: f32 = 28.;

pub struct Job {
    pub key: String,
    pub text: std::sync::Arc<str>,
    pub wide: f32,
    pub cursor: Option<usize>,
    pub title: bool,
}

pub struct Kit<'a> {
    pub page: &'a Page,
    pub vault: &'a Vault,
    pub index: &'a Index,
    pub colors: Colors,
    pub zoom: f32,
    pub letters: f32,
    pub font: &'a str,
    pub names: u64,
    pub turned: &'a BTreeMap<String, usize>,
    pub stage: bool,
    pub shapes: &'a mut Shapes,
    pub pictures: &'a mut Pictures,
    pub window: &'a mut Window,
}

impl Board {
    pub(super) fn arrange(&mut self, area: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let first = !self.ready;
        let resized = self.area.size != area.size;
        let wider = self.area.size.width != area.size.width;
        if wider {
            let board = cx.weak_entity();
            window.on_next_frame(move |_, cx| drop(board.update(cx, |_, cx| cx.notify())));
        }
        self.area = area;
        self.ready = true;
        if first || resized && self.is_doc() {
            self.hold();
        }
        self.lay_all(window, cx);
        self.mention(cx);
        if self.show.is_some() {
            return self.arrange_show(window, cx);
        }
        if std::mem::take(&mut self.settle) {
            self.center();
            self.hold();
        }
        if first || wider && self.is_doc() {
            self.center();
            self.hold();
        }
        self.show_glance();
        if let Some((_, offset)) = self.aim.take()
            && let Some(edit) = &mut self.edit
        {
            edit.buffer.go(offset.min(edit.buffer.text.len()), false);
            self.lay_all(window, cx);
            if let Some(caret) = self.caret() {
                self.view.at[1] = self.spot(caret.origin)[1] - self.seen().high() * 0.3;
                self.hold();
            }
        } else if std::mem::take(&mut self.reveal) {
            self.show_caret();
        }
    }

    fn jobs(&self, focused: bool) -> Vec<Job> {
        let cursor = |key: &str| {
            let edit =
                self.edit.as_ref().filter(|edit| focused && self.maker.is_none() && self.charter.is_none() && Self::sheet_key(&edit.place) == key)?;
            Some(edit.buffer.head)
        };
        let title = match &self.edit {
            Some(edit) if edit.place == Place::Title => edit.buffer.text.as_str().into(),
            _ => self.page.layout.title.as_str().into(),
        };
        let wide = if self.is_doc() { self.column() } else { 900. };
        let mut jobs = vec![Job { key: "title".into(), text: title, wide, cursor: None, title: true }];
        let seen = self.seen().grow(300.);
        for item in self.page.layout.items.iter().filter(|item| item.kind == Kind::Text) {
            let Some(text) = self.page.text(item) else { continue };
            if self.show.is_none() && self.sheets.contains_key(&item.id) && !seen.meets(&self.frame_of(item)) {
                continue;
            }
            jobs.push(Job { key: item.id.clone(), text: text.clone(), wide: self.limit(item), cursor: cursor(&item.id), title: false });
        }
        jobs
    }

    pub(super) fn lay_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let c = colors(cx);
        let jobs = self.jobs(self.focus.is_focused(window));
        let page = &self.page;
        self.sheets.retain(|key, _| key == "title" || page.item(key).is_some());
        self.shapes.turn();
        let book = self.book.read(cx);
        let (print, round, names, index) = (book.print.clone(), book.round, book.names, book.index.clone());
        let (letters, font) = (print.size.unwrap_or(book.saved.letters), print.font.unwrap_or_default());
        let zoom = self.view.zoom;
        for job in jobs {
            let mut hasher = DefaultHasher::new();
            (&*job.text, job.wide.to_bits(), job.cursor, zoom.to_bits(), letters.to_bits(), &font, c.dark, names, self.show.is_some())
                .hash(&mut hasher);
            if job.text.contains("[[") {
                (round, self.pictures.round, &self.turned).hash(&mut hasher);
            }
            let key = hasher.finish();
            if self.sheets.get(&job.key).is_some_and(|laid| laid.key == key) {
                continue;
            }
            let kit = Kit {
                page: &self.page,
                vault: &self.vault,
                index: &index,
                colors: c,
                zoom,
                letters,
                font: &font,
                names,
                turned: &self.turned,
                stage: self.show.is_some(),
                shapes: &mut self.shapes,
                pictures: &mut self.pictures,
                window,
            };
            let sheet = compose(&job, kit);
            let (high, wide) = (sheet.size.height.as_f32() / zoom, sheet.reach().as_f32() / zoom);
            let old = self.sheets.insert(job.key.clone(), Laid { key, sheet: Rc::new(sheet), high, wide });
            if let Some(old) = old.filter(|old| old.high < high) {
                self.make_room(&job.key, old.high, cx);
            }
        }
        if let Some(edit) = &mut self.edit {
            edit.grown = false;
        }
    }

    fn make_room(&mut self, key: &str, old: f32, cx: &mut Context<Self>) {
        let ours = self.edit.as_ref().is_some_and(|edit| edit.grown && Self::sheet_key(&edit.place) == key);
        let Some(item) = self.page.item(key).filter(|_| ours) else { return };
        let frame = self.frame_of(item);
        let items = self.page.layout.items.iter().enumerate();
        let free = items.filter(|(_, item)| item.id != key && !item.locked && item.kind != Kind::Ink);
        let mut others: Vec<_> = free.map(|(index, item)| (index, self.frame_of(item))).collect();
        let moves = frame.shove(frame.top + old, ROOM, &mut others);
        for (index, by) in &moves {
            self.page.layout.items[*index].y += by.round();
        }
        if !moves.is_empty() {
            self.touch(cx);
        }
    }
}

pub fn compose(job: &Job, kit: Kit) -> Sheet {
    let Kit { page, vault, index, colors, zoom, .. } = kit;
    let knows = |name: &str| index.resolve(name, &page.path).is_some();
    let excerpt = |name: &str| {
        let note = index.resolve(name, &page.path)?;
        let text: String = note.plain().take(6).collect::<Vec<_>>().join(" ");
        Some((note.title.clone(), plain(&text).chars().take(280).collect()))
    };
    let file = |name: &str| index.asset(vault, page, name);
    let mut desk = Desk {
        window: kit.window,
        colors,
        zoom,
        letters: if job.title { 1. } else { kit.letters },
        font: kit.font,
        names: kit.names,
        shapes: kit.shapes,
        pictures: kit.pictures,
        knows: &knows,
        excerpt: &excerpt,
        file: &file,
        turned: kit.turned,
        deep: 0,
        stage: kit.stage,
    };
    let wide = px(job.wide * zoom);
    if job.title {
        let cast = Cast { size: 31., high: 40., weight: 720., ..Cast::plain(colors.text.into()) };
        return lay_plain(&job.text, wide, cast, Mode::Raw, &mut desk);
    }
    lay(&job.text, wide, job.cursor, &mut desk)
}
