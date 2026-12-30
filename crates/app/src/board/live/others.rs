use crate::board::{Board, Drag, Place};
use crate::cloud::cloud;
use gpui::{App, Context, Task};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use vibenote_core::model::{Kind, Stroke};
use vibenote_core::page::MAIN;
use vibenote_core::text::merge::{hunks, shifted};

const HELLO: Duration = Duration::from_secs(5);
const LOST: Duration = Duration::from_secs(13);
const PACE: Duration = Duration::from_millis(80);
const GHOST: Duration = Duration::from_secs(5);
const MOST: usize = 400;
pub const LABEL: Duration = Duration::from_secs(4);

type Spot = (String, usize, usize);

#[derive(Default, Serialize, Deserialize)]
struct Word {
    page: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<Spot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ink: Option<Part>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bye: bool,
}

#[derive(Serialize, Deserialize)]
struct Part {
    from: usize,
    stroke: Stroke,
}

pub struct Other {
    pub user: i64,
    pub at: Option<Spot>,
    pub ink: Option<Stroke>,
    pub moved: Instant,
    drew: Instant,
    heard: Instant,
}

#[derive(Default)]
pub struct Others {
    pub all: BTreeMap<u64, Other>,
    said: Option<Option<Spot>>,
    drawn: Option<(String, usize)>,
    when: Option<Instant>,
    wait: Option<Task<()>>,
}

impl Board {
    fn whereabouts(&self) -> Option<Spot> {
        let edit = self.edit.as_ref()?;
        let Place::Item(id) = &edit.place else { return None };
        Some((self.page.item(id)?.src.clone(), edit.buffer.anchor, edit.buffer.head))
    }

    fn part_drawn(&self) -> Option<Part> {
        let Some(Drag::Draw(draw)) = &self.drag else { return None };
        let (stroke, all) = (&draw.stroke, draw.stroke.points.len());
        let sent =
            self.others.drawn.as_ref().filter(|(id, count)| *id == stroke.id && stroke.shape.is_none() && *count <= all).map_or(0, |drawn| drawn.1);
        if sent == all {
            return None;
        }
        let near = |value: f32| (value * 10.).round() / 10.;
        let points = stroke.points[sent..all.min(sent + MOST)].iter().map(|[x, y, press]| [near(*x), near(*y), near(*press)]).collect();
        let bare = Stroke { points: Vec::new(), id: stroke.id.clone(), color: stroke.color.clone(), rest: Default::default(), ..*stroke };
        Some(Part { from: sent, stroke: Stroke { points, ..bare } })
    }

    pub(in crate::board) fn mention(&mut self, cx: &mut Context<Self>) {
        if self.live.is_none() || self.others.all.is_empty() || self.others.wait.is_some() {
            return;
        }
        if self.others.said.as_ref() == Some(&self.whereabouts()) && self.part_drawn().is_none() {
            return;
        }
        let rest = self.others.when.map_or(Duration::ZERO, |when| PACE.saturating_sub(when.elapsed()));
        self.others.wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(rest).await;
            let _ = this.update(cx, |board, cx| {
                board.others.wait = None;
                board.signal(cx);
            });
        }));
    }

    fn signal(&mut self, cx: &mut Context<Self>) {
        let (at, ink) = (self.whereabouts(), self.part_drawn());
        if let Some(part) = &ink {
            self.others.drawn = Some((part.stroke.id.clone(), part.from + part.stroke.points.len()));
        }
        self.others.said = Some(at.clone());
        self.others.when = Some(Instant::now());
        self.utter(Word { at, ink, ..Word::default() }, cx);
    }

    fn utter(&self, word: Word, cx: &App) {
        let Some(live) = &self.live else { return };
        let word = Word { page: live.doc.id().into(), ..word };
        if let (Some(sync), Ok(data)) = (&cloud(cx).read(cx).sync, serde_json::to_vec(&word)) {
            let _ = sync.say(&live.space, &data);
        }
    }

    pub(in crate::board) fn bid(&self, cx: &App) {
        self.utter(Word { bye: true, ..Word::default() }, cx);
    }

    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.visible != visible {
            self.visible = visible;
            if visible { self.others.when = None } else { self.bid(cx) }
        }
    }

    pub(super) fn beat_others(&mut self, cx: &mut Context<Self>) {
        let (count, now) = (self.others.all.len(), Instant::now());
        self.others.all.retain(|_, other| now - other.heard < LOST);
        let mut fades = count != self.others.all.len();
        for other in self.others.all.values_mut() {
            let late = now - other.drew > GHOST;
            if other.ink.take_if(|ink| late || self.page.strokes.iter().any(|stroke| stroke.id == ink.id)).is_some() {
                fades = true;
            }
            fades |= now - other.moved < LABEL + super::BEAT * 2;
        }
        if fades {
            cx.notify();
        }
        if self.visible && self.live.is_some() && self.others.when.is_none_or(|when| when.elapsed() >= HELLO) {
            self.signal(cx);
        }
    }

    pub(super) fn listen_to(&mut self, peer: u64, user: i64, data: &[u8], cx: &mut Context<Self>) {
        let Ok(word) = serde_json::from_slice::<Word>(data) else { return };
        if self.live.as_ref().is_none_or(|live| live.doc.id() != word.page) {
            return;
        }
        cx.notify();
        if word.bye {
            self.others.all.remove(&peer);
            return;
        }
        let now = Instant::now();
        let fresh = !self.others.all.contains_key(&peer);
        let other = self.others.all.entry(peer).or_insert(Other { user, at: None, ink: None, moved: now, drew: now, heard: now });
        other.heard = now;
        if other.at != word.at {
            (other.at, other.moved) = (word.at, now);
        }
        if let Some(Part { from, stroke }) = word.ink {
            other.drew = now;
            match &mut other.ink {
                Some(ink) if ink.id == stroke.id && from > 0 && from <= ink.points.len() => {
                    ink.points.truncate(from);
                    ink.points.extend(stroke.points);
                }
                _ if from == 0 => other.ink = Some(stroke),
                _ => {}
            }
        }
        if fresh {
            self.others.drawn = None;
            if self.visible {
                self.signal(cx);
            }
        }
        cloud(cx).update(cx, |cloud, cx| cloud.meet(user, cx));
    }

    pub(super) fn item_of(&self, src: &str) -> Option<&vibenote_core::model::Item> {
        self.page.layout.items.iter().find(|item| item.kind == Kind::Text && item.src == src)
    }
}

impl Others {
    pub fn shift(&mut self, src: &str, old: &str, new: &str) {
        let src = if src == MAIN { "" } else { src };
        let mut here = self.all.values_mut().filter_map(|other| other.at.as_mut()).filter(|at| at.0 == src).peekable();
        if here.peek().is_none() {
            return;
        }
        let steps = hunks(old, new);
        here.for_each(|at| (at.1, at.2) = (shifted(at.1, &steps), shifted(at.2, &steps)));
    }
}
