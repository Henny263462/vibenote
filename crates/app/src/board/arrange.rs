use super::{Board, Laid, Place};
use crate::sheet::{Cast, Desk, Mode, Sheet, lay, lay_plain};
use crate::theme::{Colors, colors};
use gpui::{Bounds, Context, Pixels, Window, px};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use vibenote_core::markdown::plain;
use vibenote_core::model::Kind;

const ROOM: f32 = 28.;

struct Job {
    key: String,
    text: std::sync::Arc<str>,
    wide: f32,
    cursor: Option<usize>,
    title: bool,
}

impl Board {
    pub(super) fn arrange(&mut self, area: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let first = !self.ready;
        let resized = self.area.size != area.size;
        if self.area.size.width != area.size.width {
            let board = cx.weak_entity();
            window.on_next_frame(move |_, cx| drop(board.update(cx, |_, cx| cx.notify())));
        }
        self.area = area;
        self.ready = true;
        if first || resized && self.is_doc() {
            self.hold();
        }
        self.lay_all(window, cx);
        if self.show.is_some() {
            return self.arrange_show(window, cx);
        }
        if std::mem::take(&mut self.settle) {
            self.center();
            self.hold();
        }
        if first {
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
            let sheet = self.lay_one(&job, (letters, &font), names, c, &index, window);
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

    #[allow(clippy::too_many_arguments)]
    fn lay_one(
        &mut self,
        job: &Job,
        (letters, font): (f32, &str),
        names: u64,
        colors: Colors,
        index: &vibenote_core::index::Index,
        window: &mut Window,
    ) -> Sheet {
        let zoom = self.view.zoom;
        let (page, vault) = (&self.page, &self.vault);
        let knows = |name: &str| index.resolve(name, &page.path).is_some();
        let excerpt = |name: &str| {
            let note = index.resolve(name, &page.path)?;
            let text: String = note.plain().take(6).collect::<Vec<_>>().join(" ");
            Some((note.title.clone(), plain(&text).chars().take(280).collect()))
        };
        let file = |name: &str| index.asset(vault, page, name);
        let mut desk = Desk {
            window,
            colors,
            zoom,
            letters: if job.title { 1. } else { letters },
            font,
            names,
            shapes: &mut self.shapes,
            pictures: &mut self.pictures,
            knows: &knows,
            excerpt: &excerpt,
            file: &file,
            turned: &self.turned,
            deep: 0,
            stage: self.show.is_some(),
        };
        let wide = px(job.wide * zoom);
        if job.title {
            let cast = Cast { size: 31., high: 40., weight: 720., ..Cast::plain(colors.text.into()) };
            return lay_plain(&job.text, wide, cast, Mode::Raw, &mut desk);
        }
        lay(&job.text, wide, job.cursor, &mut desk)
    }
}
