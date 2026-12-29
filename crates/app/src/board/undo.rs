use super::{Board, Place};
use gpui::Context;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vibenote_core::model::{Item, Paper, Stroke};

const MOST: usize = 300;

struct Snap {
    items: Vec<Item>,
    texts: BTreeMap<String, Arc<str>>,
    strokes: Arc<Vec<Arc<Stroke>>>,
    paper: Paper,
    caret: Option<(String, usize, usize)>,
}

#[derive(Default)]
pub struct Past {
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    typed: Option<(Instant, Instant)>,
}

impl Board {
    fn snap(&self) -> Snap {
        let layout = &self.page.layout;
        let caret = self.edit.as_ref().and_then(|edit| match &edit.place {
            Place::Item(id) => Some((id.clone(), edit.buffer.anchor, edit.buffer.head)),
            _ => None,
        });
        Snap { items: layout.items.clone(), texts: self.page.texts.clone(), strokes: self.page.strokes.clone(), paper: layout.background, caret }
    }

    pub(super) fn keep_past(&mut self, typing: bool) {
        let now = Instant::now();
        let joins =
            typing && self.past.typed.is_some_and(|(first, last)| now - last < Duration::from_millis(900) && now - first < Duration::from_secs(5));
        if !joins {
            let snap = self.snap();
            self.past.undo.push(snap);
            if self.past.undo.len() > MOST {
                self.past.undo.remove(0);
            }
        }
        self.past.typed = typing.then(|| (if joins { self.past.typed.map_or(now, |typed| typed.0) } else { now }, now));
        self.past.redo.clear();
    }

    pub(super) fn part_past(&mut self) {
        self.past.typed = None;
    }

    pub(super) fn forget_past(&mut self) {
        self.past.undo.pop();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.past.redo.is_empty()
    }

    pub fn undo(&mut self, back: bool, cx: &mut Context<Self>) {
        let from = if back { &mut self.past.undo } else { &mut self.past.redo };
        let Some(snap) = from.pop() else { return };
        let here = self.snap();
        if back {
            self.past.redo.push(here)
        } else {
            self.past.undo.push(here)
        }
        self.past.typed = None;
        self.page.layout.items = snap.items;
        self.page.layout.background = snap.paper;
        self.page.texts = snap.texts;
        self.page.strokes = snap.strokes;
        self.suggest = None;
        if let Some((id, anchor, head)) = snap.caret {
            self.start(Place::Item(id), head, cx);
            if let Some(edit) = &mut self.edit {
                (edit.buffer.anchor, edit.buffer.head) = (edit.buffer.near(anchor), edit.buffer.near(head));
            }
        }
        self.after_swap();
        self.reveal = self.edit.is_some();
        self.touch(cx);
    }
}
