use super::{Board, Place};
use gpui::Context;
use std::time::{Duration, Instant};
use vibenote_core::page::Scene;
use vibenote_core::text::merge::{hunks, shifted};

const MOST: usize = 300;

struct Snap {
    scene: Scene,
    caret: Option<(String, usize, usize)>,
}

#[derive(Default)]
pub struct Past {
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    typed: Option<(Instant, Instant)>,
}

impl Past {
    pub fn learn(&mut self, base: &Scene, new: &Scene) {
        for snap in self.undo.iter_mut().chain(&mut self.redo) {
            let text = |scene: &Scene, id: &str| scene.items.iter().find(|item| item.id == id).and_then(|item| scene.texts.get(&item.src).cloned());
            let old = snap.caret.as_ref().and_then(|caret| text(&snap.scene, &caret.0));
            snap.scene.take_in(base, new, true);
            if let (Some((id, anchor, head)), Some(old)) = (&mut snap.caret, old)
                && let Some(new) = text(&snap.scene, id).filter(|new| *new != old)
            {
                let steps = hunks(&old, &new);
                (*anchor, *head) = (shifted(*anchor, &steps), shifted(*head, &steps));
            }
        }
    }
}

impl Board {
    fn snap(&self) -> Snap {
        let caret = self.edit.as_ref().and_then(|edit| match &edit.place {
            Place::Item(id) => Some((id.clone(), edit.buffer.anchor, edit.buffer.head)),
            _ => None,
        });
        Snap { scene: self.page.scene(), caret }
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
        self.page.show(snap.scene);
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
