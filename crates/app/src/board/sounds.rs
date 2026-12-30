use super::hover::Over;
use super::{Board, Drag, Said};
use crate::deck::{State, deck};
use crate::sheet::{Act, Deco, Key, key_at, share};
use gpui::{Bounds, Context, Hsla, Pixels, Point};
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use vibenote_core::ink::frame;
use vibenote_core::marks::{Marks, is_sound, line_in};
use vibenote_core::text::Buffer;
use vibenote_lang::t;

const LEAD: f32 = 2.;

pub struct Heard {
    file: PathBuf,
    index: usize,
    line: Option<(String, Range<usize>)>,
    strokes: Vec<String>,
}

pub struct Tone {
    pub state: State,
    pub marks: Vec<f32>,
}

impl Board {
    pub(super) fn run_sound(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        match id {
            "sound.record" if deck(cx).read(cx).tape.is_some() => deck(cx).update(cx, |deck, cx| deck.stop(cx)),
            "sound.record" => self.record(cx),
            "sound.pause" => deck(cx).update(cx, |deck, cx| deck.hold(cx)),
            "sound.here" => {
                if let Some((file, at)) = self.sound_here() {
                    deck(cx).update(cx, |deck, cx| deck.play(&file, Some((at - LEAD).max(0.)), cx));
                }
            }
            _ => return false,
        }
        true
    }

    fn record(&mut self, cx: &mut Context<Self>) {
        if self.is_barred(cx) {
            return self.refuse(cx);
        }
        let stem = format!("{} {}", t("Recording"), vibenote_core::now().strftime("%Y-%m-%d %H-%M"));
        let name = self.page.own_name(&stem, "m4a");
        let src = match self.page.store_asset(&self.vault, &name, b"") {
            Ok(src) => src,
            Err(error) => return cx.emit(Said::Problem(format!("{error:#}"))),
        };
        let file = self.page.asset(&self.vault, &src);
        let path = self.page.path.clone();
        let work = deck(cx).update(cx, |deck, cx| deck.record(file.clone(), path, cx));
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |board, cx| match done {
                Ok(()) => {
                    let text = format!("![[{src}]]\n");
                    board.alter_or_start(cx, |buffer| buffer.put_block(&text, text.len()));
                }
                Err(problem) => {
                    let _ = std::fs::remove_file(&file);
                    cx.emit(Said::Problem(problem));
                }
            });
        })
        .detach();
    }

    pub(super) fn note_typed(&mut self, id: &str, buffer: &Buffer, cx: &mut Context<Self>) {
        let line = buffer.line(buffer.head);
        let row = buffer.text[..line.start].matches('\n').count();
        if !buffer.text[line.clone()].trim_start().starts_with("![[") {
            deck(cx).update(cx, |deck, _| deck.taped(|marks, at| marks.typed(at, id, row, &buffer.text[line])));
        }
    }

    pub(super) fn note_drawn(&mut self, id: &str, cx: &mut Context<Self>) {
        deck(cx).update(cx, |deck, _| deck.taped(|marks, at| marks.drew(at, id)));
    }

    fn sound_files(&self) -> Vec<PathBuf> {
        let texts = self.page.texts.values();
        let names = texts.flat_map(|text| text.split("[[").skip(1).filter_map(|rest| rest.split([']', '|', '#']).next()));
        names.filter(|name| is_sound(name)).map(|name| self.page.asset(&self.vault, name)).collect()
    }

    pub fn sound_here(&self) -> Option<(PathBuf, f32)> {
        let all = || self.sound_files().into_iter().map(|file| (Marks::read(&file), file));
        if let Some(edit) = &self.edit {
            let line = &edit.buffer.text[edit.buffer.line(edit.buffer.head)];
            return all().find_map(|(marks, file)| Some((file, marks.time_of(line)?)));
        }
        let picked = &self.picked.strokes;
        all().find_map(|(marks, file)| {
            let times = picked.iter().filter_map(|id| marks.time_of_stroke(id));
            Some((file, times.reduce(f32::min)?))
        })
    }

    pub(super) fn listen(&mut self, cx: &mut Context<Self>) {
        let shelf = deck(cx);
        let now = shelf.read(cx).now().map(|(play, index)| (play.file.clone(), index));
        cx.notify();
        let Some((file, index)) = now else { return self.heard = None };
        if self.heard.as_ref().is_some_and(|heard| heard.file == file && heard.index == index) {
            return;
        }
        let mark = shelf.read(cx).play.as_ref().map(|play| play.marks.marks[index].clone()).unwrap_or_default();
        let mine = self.sound_files().contains(&file);
        let texts = self.page.layout.items.iter().filter(|_| mine && !mark.text.is_empty());
        let texts = texts.filter_map(|item| Some((item.id.clone(), line_in(self.page.text(item)?, &mark.text)?)));
        let line = texts.max_by(|one, two| one.1.1.total_cmp(&two.1.1)).map(|(id, (range, _))| (id, range));
        self.heard = Some(Heard { file, index, line, strokes: if mine { mark.strokes } else { Vec::new() } });
        if self.edit.is_none()
            && let Some(area) = self.heard_areas().into_iter().reduce(|all, one| all.union(&one))
            && (area.top() < self.area.top() || area.bottom() > self.area.bottom())
        {
            self.show_spot(self.spot(area.origin));
        }
    }

    fn heard_areas(&self) -> Vec<Bounds<Pixels>> {
        let Some(heard) = &self.heard else { return Vec::new() };
        let strokes = self.page.strokes.iter().filter(|stroke| heard.strokes.contains(&stroke.id));
        let mut out: Vec<_> =
            strokes.map(|stroke| frame(stroke)).reduce(|all, one| all.join(one)).map(|area| self.screen(&area)).into_iter().collect();
        if let Some((id, range)) = &heard.line
            && let (Some(item), Some(laid)) = (self.page.item(id), self.sheets.get(id))
        {
            let origin = self.dot([item.x, item.y]);
            out.extend(laid.sheet.rects(range.clone()).into_iter().map(|area| area + origin));
        }
        out
    }

    pub(super) fn heard_marks(&self, color: Hsla) -> Vec<(Bounds<Pixels>, Hsla)> {
        let reach = gpui::px(3. * self.view.zoom);
        self.heard_areas().into_iter().map(|area| (area.dilate(reach), color)).collect()
    }

    pub(super) fn tones(&self, id: &str, cx: &mut gpui::App) -> HashMap<String, Tone> {
        let Some(laid) = self.sheets.get(id) else { return HashMap::new() };
        let names = laid.sheet.decos.iter().filter_map(|deco| if let Deco::Sound { name, .. } = deco { Some(name.clone()) } else { None });
        let tone = |name: String, cx: &mut gpui::App| {
            let file = self.sound_file(&name, cx);
            deck(cx).update(cx, |deck, cx| {
                let state = deck.state(&file, cx);
                let marks = deck.play.as_ref().filter(|play| play.file == file).map(|play| play.marks.marks.iter().map(|mark| mark.at).collect());
                (name, Tone { state, marks: marks.unwrap_or_default() })
            })
        };
        names.map(|name| tone(name, cx)).collect()
    }

    fn sound_file(&self, name: &str, cx: &gpui::App) -> PathBuf {
        self.book.read(cx).index.asset(&self.vault, &self.page, name)
    }

    fn sound_area(&self, id: &str, wanted: &str) -> Option<Bounds<Pixels>> {
        let item = self.page.item(id)?;
        let origin = self.dot([item.x, item.y]);
        let mut decos = self.sheets.get(id)?.sheet.decos.iter();
        decos.find_map(|deco| if let Deco::Sound { area, name } = deco { (name == wanted).then(|| *area + origin) } else { None })
    }

    pub(super) fn sound_key(&self, id: &str, name: &str, at: Point<Pixels>, cx: &mut gpui::App) -> Option<Key> {
        let (area, file) = (self.sound_area(id, name)?, self.sound_file(name, cx));
        let state = deck(cx).update(cx, |deck, cx| deck.state(&file, cx));
        key_at(area, at, self.view.zoom, state)
    }

    pub(super) fn press_sound(&mut self, id: &str, name: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (key, file) = (self.sound_key(id, name, at, cx), self.sound_file(name, cx));
        let taped = deck(cx).read(cx).tape.as_ref().is_some_and(|tape| tape.file == file);
        deck(cx).update(cx, |deck, cx| match key {
            Some(Key::Main) if taped => deck.stop(cx),
            Some(Key::Main) => deck.play(&file, None, cx),
            Some(Key::Side) if taped => deck.hold(cx),
            Some(Key::Side) => deck.faster(cx),
            Some(Key::Seek(share)) => deck.seek(&file, share, cx),
            None => {}
        });
        if matches!(key, Some(Key::Seek(_))) {
            self.drag = Some(Drag::Seek { id: id.into(), name: name.into() });
        }
    }

    pub(super) fn seek_to(&mut self, id: &str, name: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(area) = self.sound_area(id, name) else { return };
        let (file, share) = (self.sound_file(name, cx), share(area, at, self.view.zoom));
        deck(cx).update(cx, |deck, cx| deck.seek(&file, share, cx));
    }

    pub(super) fn feel_sound(&mut self, cx: &mut Context<Self>) {
        let over = if let Over::Hot(id, Act::Sound(name)) = &self.over { Some((id.clone(), name.clone())) } else { None };
        self.keyed = over.is_some_and(|(id, name)| self.sound_key(&id, &name, self.mouse, cx).is_some());
    }
}
