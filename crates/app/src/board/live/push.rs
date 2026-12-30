use super::{Live, carry};
use crate::board::{Board, Said};
use crate::cloud::cloud;
use gpui::Context;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vibenote_core::model::Kind;
use vibenote_core::page::{Page, swaps};
use vibenote_lang::tf;
use vibesync::{Result, set_text};

const PACE: Duration = Duration::from_millis(120);

impl Board {
    pub(in crate::board) fn push_soon(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.live.as_mut().filter(|live| live.wait.is_none()) else { return };
        let rest = PACE.saturating_sub(live.last.elapsed());
        live.wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(rest).await;
            let _ = this.update(cx, |board, cx| board.push(cx));
        }));
    }

    pub(in crate::board) fn push(&mut self, cx: &mut Context<Self>) {
        self.pull(cx);
        let barred = self.is_barred(cx);
        let Some(mut live) = self.live.take() else { return };
        live.wait = None;
        live.last = Instant::now();
        if barred || !self.vault.at(&self.page.path).is_file() || self.send(&mut live, cx).is_ok() {
            self.live = Some(live);
        }
    }

    fn send(&mut self, live: &mut Live, cx: &mut Context<Self>) -> Result<()> {
        let shelf = cloud(cx);
        if !Arc::ptr_eq(&self.page.strokes, &live.base.strokes) && self.page.strokes != live.base.strokes {
            if live.pads.is_empty() {
                if let Err(error) = self.page.save_strokes(&self.vault) {
                    cx.emit(Said::Problem(tf("Saving failed: {}", &[&format!("{error:#}")])));
                }
                shelf.read(cx).nudge(&live.space);
            } else {
                live.draw(&self.page.strokes)?;
                live.pads.iter().for_each(|pad| shelf.read(cx).edited(&live.space, &pad.doc));
                let first = &live.pads[0].src;
                let strokes = self.page.strokes.clone();
                if let Some(item) = self.page.layout.items.iter_mut().find(|item| item.kind == Kind::Ink && item.src == *first) {
                    item.cover(&strokes);
                }
            }
        }
        self.page.order();
        let raw = self.page.source();
        if raw != live.raw {
            let text = live.twin.get_text("text");
            for swap in swaps(&live.raw, &raw) {
                text.insert(swap.start, &swap.text)?;
                text.delete(swap.start + swap.text.chars().count(), swap.gone)?;
            }
            set_text(&text, &raw)?;
            live.twin.commit();
            live.doc.edit(|loro| carry(&live.twin, loro))?;
            shelf.read(cx).edited(&live.space, &live.doc);
            live.base = Page::draft(&raw);
            live.raw = raw;
        }
        live.base.strokes = self.page.strokes.clone();
        self.page.settle(&live.raw);
        Ok(())
    }
}
