use super::{Board, Said, Tool};
use gpui::{ClipboardItem, Context};
use std::sync::Arc;
use vibenote_core::ink::frame;
use vibenote_core::model::{Nib, Stroke};
use vibenote_hand::Row;
use vibenote_lang::t;

const LEAST: f32 = 260.;

pub fn lines_of<'a>(strokes: impl Iterator<Item = &'a Stroke>) -> (Vec<&'a Stroke>, Vec<Vec<[f32; 2]>>) {
    let kept: Vec<&Stroke> = strokes.filter(|stroke| stroke.tool == Nib::Pen && stroke.shape.is_none() && !stroke.points.is_empty()).collect();
    let lines = kept.iter().map(|stroke| stroke.points.iter().map(|[x, y, _]| [*x, *y]).collect()).collect();
    (kept, lines)
}

impl Board {
    pub(super) fn run_reads(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        match id {
            "pick.read" => self.read_hand(false, cx),
            "pick.read.copy" => self.read_hand(true, cx),
            _ => return false,
        }
        true
    }

    fn read_hand(&mut self, copies: bool, cx: &mut Context<Self>) {
        if self.picked.strokes.is_empty() {
            self.choose(Tool::Lasso, cx);
            return cx.emit(Said::Note(t("Circle the handwriting first, then choose this again.").into()));
        }
        let picked: Vec<Arc<Stroke>> = self.page.strokes.iter().filter(|stroke| self.picked.strokes.contains(&stroke.id)).cloned().collect();
        let work = cx.background_executor().spawn(async move {
            let (kept, lines) = lines_of(picked.iter().map(Arc::as_ref));
            let ids: Vec<String> = kept.iter().map(|stroke| stroke.id.clone()).collect();
            vibenote_hand::is_ready().then(|| vibenote_hand::read(&lines, true)).map(|rows| (ids, rows))
        });
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |board, cx| match done {
                None => cx.emit(Said::Problem(
                    t("Windows has no handwriting recognition yet. Add it in the Windows settings under Time & language, Language & region.").into(),
                )),
                Some((_, Err(error))) => cx.emit(Said::Problem(format!("{error:#}"))),
                Some((_, Ok(rows))) if rows.is_empty() => cx.emit(Said::Note(t("No handwriting found.").into())),
                Some((_, Ok(rows))) if copies => {
                    crate::pocket::put(ClipboardItem::new_string(vibenote_hand::text_of(&rows)), cx);
                    cx.emit(Said::Note(t("Copied as text.").into()));
                }
                Some((ids, Ok(rows))) => board.set_hand(&ids, &rows, cx),
            });
        })
        .detach();
    }

    fn set_hand(&mut self, ids: &[String], rows: &[Row], cx: &mut Context<Self>) {
        let used: Vec<&String> = rows.iter().flat_map(|row| &row.strokes).filter_map(|place| ids.get(*place)).collect();
        let mine = |stroke: &Arc<Stroke>| used.contains(&&stroke.id);
        let area = self.page.strokes.iter().filter(|stroke| mine(stroke)).map(|stroke| frame(stroke)).reduce(|all, one| all.join(one));
        let Some(area) = area else { return };
        self.finish(cx);
        self.keep_past(false);
        Arc::make_mut(&mut self.page.strokes).retain(|stroke| !mine(stroke));
        let top = self.page.top() + 1;
        let id = self.page.add_text(&vibenote_hand::text_of(rows), area.left.round(), area.top.round());
        if let Some(item) = self.page.item_mut(&id) {
            item.w = Some(area.wide().max(LEAST).round());
            item.z = top;
        }
        self.picked.clear();
        self.picked.items.insert(id);
        self.tool = Tool::Point;
        self.touch(cx);
    }
}
