mod flags;
mod others;
mod pads;
mod pull;
mod push;

pub use others::Others;

use super::Board;
use crate::cloud::cloud;
use gpui::{Context, Task};
use pads::Pad;
use std::time::{Duration, Instant};
use vibenote_core::page::Scene;
use vibesync::loro::{ExportMode, LoroDoc, LoroError, LoroResult};
use vibesync::{Doc, Event};

const BEAT: Duration = Duration::from_secs(1);
const PATIENCE: u8 = 3;

pub struct Live {
    pub space: String,
    pub doc: Doc,
    twin: LoroDoc,
    raw: String,
    base: Scene,
    pads: Vec<Pad>,
    last: Instant,
    wait: Option<Task<()>>,
}

fn carry(from: &LoroDoc, to: &LoroDoc) -> LoroResult<()> {
    let known = to.oplog_vv();
    if from.oplog_vv() == known {
        return Ok(());
    }
    let news = from.export(ExportMode::updates(&known)).map_err(|error| LoroError::DecodeError(error.to_string().into()))?;
    to.import(&news).map(drop)
}

impl Board {
    pub(super) fn pulse_live(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while this.update(cx, |board, cx| board.beat_live(cx)).is_ok() {
                cx.background_executor().timer(BEAT).await;
            }
        })
    }

    fn beat_live(&mut self, cx: &mut Context<Self>) {
        let shelf = cloud(cx).read(cx);
        let space = shelf.here(cx).filter(|_| self.is_doc());
        self.page.shared = shelf.share_at(&self.vault.root, cx).is_some();
        let now = space.as_ref().and_then(|space| shelf.page(space, &self.page.path));
        let stays = self
            .live
            .as_ref()
            .is_some_and(|live| space.as_deref() == Some(live.space.as_str()) && now.as_ref().is_none_or(|doc| doc.id() == live.doc.id()));
        if self.live.is_some() && !stays {
            self.unlink(cx);
        }
        if now.is_none() && self.chase(cx) {
            return;
        }
        match (space, now) {
            (Some(space), Some(doc)) if self.live.is_none() => self.join(space, doc, cx),
            _ => self.pull(cx),
        }
        self.beat_others(cx);
    }

    fn chase(&self, cx: &mut Context<Self>) -> bool {
        let Some(live) = self.live.as_ref().filter(|_| !self.vault.at(&self.page.path).exists()) else { return false };
        let new = cloud(cx).read(cx).path(&live.space, live.doc.id(), cx).filter(|new| *new != self.page.path);
        let Some(new) = new.filter(|new| self.vault.at(new).is_file()) else { return false };
        let moved = vec![(self.page.path.clone(), new)];
        self.book.clone().update(cx, |book, cx| book.follow(moved, cx));
        true
    }

    fn join(&mut self, space: String, doc: Doc, cx: &mut Context<Self>) {
        self.tries = if doc.text("text") == *self.page.mark() { PATIENCE } else { self.tries + 1 };
        if self.tries < PATIENCE {
            return;
        }
        self.tries = 0;
        let twin = doc.loro().fork();
        let (raw, base) = (self.page.mark().to_string(), self.page.known());
        self.live = Some(Live { space, doc, twin, raw, base, pads: Vec::new(), last: Instant::now(), wait: None });
        self.pull(cx);
        self.push_soon(cx);
    }

    pub(super) fn unlink(&mut self, cx: &mut Context<Self>) {
        self.bid(cx);
        self.live = None;
        self.others = Others::default();
    }

    pub(super) fn told(&mut self, event: &Event, cx: &mut Context<Self>) {
        match event {
            Event::Changed { space, doc } => {
                let mine = self.live.as_ref().is_some_and(|live| live.space == *space && live.owns(doc));
                if mine {
                    self.pull(cx);
                }
            }
            Event::Said { space, peer, user, data } if self.live.as_ref().is_some_and(|live| live.space == *space) => {
                self.listen_to(*peer, *user, data, cx);
            }
            Event::Gone { peer } => {
                if self.others.all.remove(peer).is_some() {
                    cx.notify();
                }
            }
            Event::Spaces | Event::Account => self.beat_live(cx),
            _ => {}
        }
    }

    pub fn is_barred(&self, cx: &gpui::App) -> bool {
        self.book.read(cx).barred
    }

    pub fn land(&mut self, cx: &mut Context<Self>) {
        self.save(cx);
        let Some(live) = &self.live else { return };
        let (file, start) = (self.vault.at(&self.page.path), Instant::now());
        while file.is_file() && start.elapsed() < Duration::from_millis(900) {
            let raw = live.doc.text("text");
            if vibenote_core::files::read_text(&file).is_ok_and(|text| text == raw) {
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

impl Live {
    fn owns(&self, doc: &str) -> bool {
        self.doc.id() == doc || self.pads.iter().any(|pad| pad.doc.id() == doc)
    }
}
