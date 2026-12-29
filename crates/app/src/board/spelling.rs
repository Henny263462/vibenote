use super::{Board, Edit, Laid, Place, Said};
use crate::book::book;
use crate::speller::speller;
use crate::theme::Colors;
use gpui::{Context, Pixels, Point, Task, UnderlineStyle, Window, point, px};
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;
use vibenote_core::model::{Item, Kind as Sort};
use vibenote_lang::t;
use vibenote_spell::{Kind, Wish, strips, typed, upper};

const SETTLE: Duration = Duration::from_millis(60);
const PAUSE: Duration = Duration::from_millis(300);
const LONG: usize = 60_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Slip {
    pub range: Range<usize>,
    pub kind: Kind,
    pub language: String,
}

pub struct Seen {
    text: Arc<str>,
    round: u64,
    wish: Wish,
    list: Vec<Slip>,
    due: bool,
    wait: Option<Task<()>>,
}

impl Seen {
    fn follow(&mut self, text: &Arc<str>) {
        let (old, new) = (self.text.as_bytes(), text.as_bytes());
        let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
        let end = old.len() - tail;
        self.list.retain(|slip| slip.range.end < head || slip.range.start > end);
        for slip in self.list.iter_mut().filter(|slip| slip.range.start > end) {
            slip.range = slip.range.start + new.len() - old.len()..slip.range.end + new.len() - old.len();
        }
        self.text = text.clone();
    }
}

pub struct Fixes {
    pub id: String,
    pub slip: Slip,
    pub word: String,
    pub list: Vec<String>,
    pub keyed: bool,
}

impl Board {
    pub(super) fn look_over(&mut self, cx: &mut Context<Self>) {
        let speller = speller(cx);
        let Some(wish) = speller.read(cx).wish(self.page.language(), &book(cx).read(cx).saved) else { return self.slips.clear() };
        let round = speller.read(cx).round;
        let items = self.page.layout.items.iter().filter(|item| item.kind == Sort::Text);
        let texts: Vec<(String, Arc<str>)> = items.filter_map(|item| Some((item.id.clone(), self.page.texts.get(&item.src)?.clone()))).collect();
        self.slips.retain(|id, _| texts.iter().any(|(own, _)| own == id));
        for (id, text) in texts {
            if let Some(seen) = self.slips.get_mut(&id).filter(|seen| !seen.due && seen.round == round && seen.wish == wish) {
                if seen.text == text {
                    continue;
                }
                if text.len() > LONG {
                    seen.follow(&text);
                    seen.wait = Some(Self::later(id, cx));
                    continue;
                }
            }
            let strips = strips(&text);
            let found = speller.update(cx, |speller, cx| speller.read(&strips, wish.clone(), cx));
            let slips = strips.iter().zip(&found).flat_map(|(strip, flaws)| {
                flaws.iter().flat_map(|flaws| flaws.iter()).map(|flaw| Slip {
                    range: strip.start + flaw.range.start..strip.start + flaw.range.end,
                    kind: flaw.kind,
                    language: flaw.language.clone(),
                })
            });
            let list = slips.collect();
            self.slips.insert(id, Seen { text, round, wish: wish.clone(), list, due: false, wait: None });
        }
    }

    fn later(id: String, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |board, cx| {
                if let Some(seen) = board.slips.get_mut(&id) {
                    seen.due = true;
                    cx.notify();
                }
            });
        })
    }

    pub(super) fn paint_slips(&self, item: &Item, laid: &Laid, c: &Colors, window: &mut Window) {
        let Some(seen) = self.slips.get(&item.id).filter(|seen| self.show.is_none() && !seen.list.is_empty()) else { return };
        if self.page.texts.get(&item.src) != Some(&seen.text) {
            return;
        }
        let (origin, z) = (self.dot([item.x, item.y]), self.view.zoom);
        let shown = laid.sheet.seen(self.area.top() - origin.y, self.area.bottom() - origin.y);
        let edit = self.edit.as_ref().filter(|edit| edit.fresh && Self::sheet_key(&edit.place) == item.id);
        let head = edit.map(|edit| edit.buffer.head);
        for slip in seen.list.iter().filter(|slip| slip.range.end > shown.start && slip.range.start < shown.end) {
            if head.is_some_and(|head| slip.range.start <= head && head <= slip.range.end) {
                continue;
            }
            let color = if slip.kind == Kind::Word { c.danger } else { gpui::rgb(0x2f7de1) };
            let style = UnderlineStyle { thickness: px((1.2 * z).max(1.)), color: Some(color.into()), wavy: true };
            for area in laid.sheet.rects(slip.range.clone()) {
                let at = point(area.left(), area.bottom() - area.size.height * 0.17);
                window.paint_underline(origin + at, area.size.width, &style);
            }
        }
    }

    fn slip_at(&self, id: &str, at: usize) -> Option<Slip> {
        let seen = self.slips.get(id)?;
        seen.list.iter().filter(|slip| slip.range.start <= at && at <= slip.range.end).min_by_key(|slip| slip.range.len()).cloned()
    }

    pub(super) fn open_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.fixes = None;
        let here = self.edit.as_ref().filter(|_| self.aimed.is_none() && self.charted.is_none() && self.picked.is_empty()).and_then(|edit| {
            let Place::Item(id) = &edit.place else { return None };
            let index = self.index_at(&edit.place, at);
            self.slip_at(id, index).map(|slip| (id.clone(), slip))
        });
        match here {
            Some((id, slip)) => self.offer(id, slip, Some(at), cx),
            None => cx.emit(Said::Menu(at)),
        }
    }

    fn offer(&mut self, id: String, slip: Slip, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let Some(word) = self.slips.get(&id).and_then(|seen| seen.text.get(slip.range.clone())).map(String::from) else { return };
        let answer = (slip.kind == Kind::Word).then(|| {
            let (word, language) = (word.clone(), slip.language.clone());
            speller(cx).read(cx).ask(move |checker| checker.suggest(&language, &word))
        });
        let ready = match slip.kind {
            Kind::Double => word.split(' ').next().map(String::from),
            Kind::Space => Some(" ".into()),
            Kind::Capital => Some(upper(&word)),
            Kind::Word => None,
        };
        let keyed = at.is_none();
        cx.spawn(async move |this, cx| {
            let list = match answer {
                Some(answer) => answer.await.unwrap_or_default(),
                None => ready.into_iter().collect(),
            };
            if keyed {
                cx.background_executor().timer(SETTLE).await;
            }
            let _ = this.update(cx, |board, cx| {
                let low = || board.caret().map(|caret| caret.bottom_left() + point(px(0.), px(6.)));
                let Some(at) = at.or_else(low) else { return };
                board.fixes = Some(Fixes { id, slip, word, list, keyed });
                cx.emit(Said::Menu(at));
            });
        })
        .detach();
    }

    pub fn mend(&mut self, new: &str, cx: &mut Context<Self>) {
        let Some(fixes) = self.fixes.take() else { return };
        let same = |board: &Self| {
            let text = board.edit.as_ref().and_then(|edit| edit.buffer.text.get(fixes.slip.range.clone()));
            text == Some(fixes.word.as_str())
        };
        self.start(Place::Item(fixes.id.clone()), fixes.slip.range.end, cx);
        if same(self) {
            self.alter(false, cx, |buffer| buffer.replace(fixes.slip.range.clone(), new));
        }
    }

    pub(super) fn run_spell(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        match id {
            "spell.on" => self.book.update(cx, |book, cx| book.set(cx, |saved| saved.spelling.on = !saved.spelling.on)),
            "spell.next" => self.next_slip(true, cx),
            "spell.last" => self.next_slip(false, cx),
            _ => return false,
        }
        true
    }

    fn next_slip(&mut self, on: bool, cx: &mut Context<Self>) {
        let mut items: Vec<&Item> = self.page.layout.items.iter().filter(|item| item.kind == Sort::Text).collect();
        items.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        let place = self.edit.as_ref().and_then(|edit| {
            let index = items.iter().position(|item| Self::sheet_key(&edit.place) == item.id)?;
            let range = edit.buffer.range();
            Some((index, range.start + (on && !range.is_empty()) as usize))
        });
        let mut all: Vec<(usize, Slip)> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            all.extend(self.slips.get(&item.id).into_iter().flat_map(|seen| seen.list.iter().map(|slip| (index, slip.clone()))));
        }
        let start = |entry: &(usize, Slip)| (entry.0, entry.1.range.start);
        let next = match (place, on) {
            (Some(place), true) => all.iter().find(|entry| start(entry) >= place).or(all.first()),
            (Some(place), false) => all.iter().rev().find(|entry| start(entry) < place).or(all.last()),
            (None, true) => all.first(),
            (None, false) => all.last(),
        };
        let Some((index, slip)) = next.cloned() else {
            let on = self.book.read(cx).saved.spelling.on;
            let text = if on { t("No mistakes found on this page") } else { t("The spelling check is turned off") };
            return cx.emit(Said::Note(text.into()));
        };
        let id = items[index].id.clone();
        self.choose(super::Tool::Point, cx);
        self.start(Place::Item(id.clone()), slip.range.start, cx);
        self.alter(false, cx, |buffer| buffer.select(slip.range.clone()));
        self.offer(id, slip, None, cx);
    }

    pub(super) fn curl(&mut self, at: usize, cx: &mut Context<Self>) {
        let saved = &self.book.read(cx).saved;
        let Some(Edit { place: Place::Item(id), buffer, .. }) = self.edit.as_ref().filter(|_| saved.spelling.on && saved.spelling.quotes) else {
            return;
        };
        let line = buffer.line(at);
        let near = self.slips.get(id).and_then(|seen| {
            let language = seen.list.iter().find(|slip| line.contains(&slip.range.start)).map(|slip| slip.language.clone());
            language.or_else(|| seen.wish.languages.first().cloned())
        });
        let language = near.unwrap_or_else(|| vibenote_lang::code().into());
        let Some(mark) = typed(&buffer.text, at, &language) else { return };
        self.alter(false, cx, |buffer| buffer.replace(at..at + 1, mark));
    }
}

impl Board {
    pub fn speak(&mut self, language: Option<&str>, cx: &mut Context<Self>) {
        self.page.speak(language);
        self.touch(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_text_while_typing() {
        let slip = |range| Slip { range, kind: Kind::Word, language: "de-DE".into() };
        let list = vec![slip(0..3), slip(8..11), slip(16..19)];
        let mut seen = Seen { text: "abc der xyz und qrs".into(), round: 0, wish: Wish::default(), list, due: false, wait: None };
        seen.follow(&"abc der xäyz und qrs".into());
        assert_eq!(seen.list.iter().map(|slip| &seen.text[slip.range.clone()]).collect::<Vec<_>>(), ["abc", "qrs"]);
        seen.follow(&"abc qrs".into());
        assert_eq!(seen.list.iter().map(|slip| &seen.text[slip.range.clone()]).collect::<Vec<_>>(), ["abc"]);
    }
}
