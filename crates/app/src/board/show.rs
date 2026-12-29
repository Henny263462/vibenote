use super::edit::{DATE, TITLE};
use super::{Board, Said, Tool, View};
use gpui::{Bounds, Context, Pixels, Point, Task, Window, px};
use std::time::{Duration, Instant};
use vibenote_core::ink::{Frame, frame};
use vibenote_core::model::Kind;
use vibenote_core::page::MAIN;
use vibenote_core::slides::cuts;

pub const COLUMN: f32 = 620.;
const REST: Duration = Duration::from_millis(2500);

pub struct Show {
    pub slide: usize,
    pub frames: Vec<Frame>,
    pub laser: bool,
    pub black: bool,
    pub trail: Vec<(Point<Pixels>, Instant)>,
    pub turned: Instant,
    pub way: f32,
    down: f32,
    fresh: bool,
    back: (View, Tool),
    wheel: (f32, Instant),
    moved: Instant,
    rest: Option<Task<()>>,
}

impl Show {
    pub fn rests(&self) -> bool {
        self.moved.elapsed() >= REST
    }
}

impl Board {
    pub fn begin_show(&mut self, here: bool, cx: &mut Context<Self>) {
        self.finish(cx);
        self.save(cx);
        self.picked.clear();
        (self.find, self.pop, self.charter, self.drag) = (None, None, None, None);
        let middle = self.seen().middle()[1];
        let at = self.frames().iter().rposition(|frame| frame.top <= middle).filter(|_| here);
        let now = Instant::now();
        self.show = Some(Show {
            slide: at.unwrap_or(0),
            frames: Vec::new(),
            laser: false,
            black: false,
            trail: Vec::new(),
            turned: now,
            way: 0.,
            down: 0.,
            fresh: true,
            back: (self.view, std::mem::replace(&mut self.tool, Tool::Point)),
            wheel: (0., now),
            moved: now,
            rest: None,
        });
        self.stir(cx);
    }

    pub fn end_show(&mut self, cx: &mut Context<Self>) {
        let Some(show) = self.show.take() else { return };
        (self.view, self.tool) = show.back;
        if let Some(frame) = show.frames.get(show.slide).filter(|_| show.slide > 0) {
            self.view.at[1] = frame.top - 40.;
        }
        self.settle = true;
        cx.emit(Said::Run("view.end"));
        cx.notify();
    }

    fn frames(&self) -> Vec<Frame> {
        let Some((item, laid)) = self.page.item(MAIN).filter(|_| self.is_doc()).and_then(|item| Some((item, self.sheets.get(MAIN)?))) else {
            return vec![self.content()];
        };
        let text = self.page.text(item).map(|text| &**text).unwrap_or_default();
        let (cuts, z, wide) = (cuts(text), self.view.zoom, self.column());
        let chunks = &laid.sheet.chunks;
        let mut spans: Vec<(f32, f32)> = Vec::new();
        for cut in &cuts {
            let own = chunks.iter().filter(|chunk| {
                !chunk.src.is_empty() && chunk.src.start >= cut.range.start && chunk.src.start < cut.range.end.max(cut.range.start + 1)
            });
            let (top, bottom) =
                own.fold((f32::MAX, f32::MIN), |(top, bottom), chunk| (top.min(chunk.area.top().as_f32()), bottom.max(chunk.area.bottom().as_f32())));
            if top < bottom {
                spans.push((item.y + top / z, item.y + bottom / z));
            }
        }
        let first = cuts.first().map(|cut| cut.title.to_lowercase());
        let titled = first.is_some_and(|title| title == self.page.layout.title.trim().to_lowercase());
        match spans.first_mut().filter(|_| cuts.first().is_some_and(|cut| cut.title.is_empty())) {
            Some(intro) => intro.0 = TITLE,
            None if !titled => spans.insert(0, (TITLE, DATE + 30.)),
            None => {}
        }
        let starts: Vec<f32> = spans.iter().map(|span| span.0).collect();
        let home = |frame: &Frame| starts.iter().rposition(|start| *start <= frame.middle()[1]).unwrap_or(0);
        for deco in &laid.sheet.decos {
            let area = deco.area();
            let (top, bottom) = (item.y + area.top().as_f32() / z, item.y + area.bottom().as_f32() / z);
            let at = home(&Frame::new(0., top, 1., bottom - top));
            if top < spans[at].1 + 12. {
                spans[at].1 = spans[at].1.max(bottom);
            }
        }
        let (left, right) = (item.x.min(0.), wide.max(item.x + self.width(item)));
        let mut out: Vec<Frame> = spans.iter().map(|(top, bottom)| Frame::new(left, *top, right - left, bottom - top)).collect();
        let things = self.page.layout.items.iter().filter(|item| item.id != MAIN && item.kind != Kind::Ink).map(|item| self.frame_of(item));
        for thing in things.chain(self.page.strokes.iter().map(|stroke| frame(stroke))) {
            let at = home(&thing);
            out[at] = out[at].join(thing);
        }
        out
    }

    pub(super) fn arrange_show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (wide, high) = (self.area.size.width.as_f32(), self.area.size.height.as_f32());
        for _ in 0..2 {
            let frames = self.frames();
            let old = self.view.zoom;
            let Some(show) = &mut self.show else { return };
            show.slide = show.slide.min(frames.len() - 1);
            let frame = frames[show.slide];
            show.frames = frames;
            let across = wide * 0.84 / frame.wide().max(1.);
            let zoom = across.min(high * 0.8 / frame.high().max(1.)).min(wide / 760.).max(across.min(wide / 1300.));
            if (zoom / old - 1.).abs() < if show.fresh { 0.0001 } else { 0.03 } {
                break;
            }
            self.view.zoom = zoom;
            self.lay_all(window, cx);
        }
        let frames = self.frames();
        let z = self.view.zoom;
        let Some(show) = &mut self.show else { return };
        (show.frames, show.fresh) = (frames, false);
        let Some(frame) = show.frames.get(show.slide).copied() else { return };
        let (room, edge) = (high / z, high * 0.08 / z);
        let over = (frame.high() + edge * 2. - room).max(0.);
        show.down = show.down.clamp(0., over);
        let top = if over > 0. { frame.top - edge + show.down } else { frame.top - (room - frame.high()) / 2. };
        self.view.at = [frame.left - (wide / z - frame.wide()) / 2., top];
    }

    pub fn turn(&mut self, on: bool, cx: &mut Context<Self>) {
        let page = self.area.size.height.as_f32() / self.view.zoom;
        let Some(show) = &mut self.show else { return };
        let Some(frame) = show.frames.get(show.slide).copied() else { return };
        cx.notify();
        if std::mem::take(&mut show.black) {
            return;
        }
        let over = frame.high() + page * 0.16 - page;
        if on && show.down < over - 1. {
            show.down += page * 0.75;
        } else if !on && show.down > 0. {
            show.down -= page * 0.75;
        } else if on && show.slide + 1 < show.frames.len() {
            self.leap(self.show.as_ref().map_or(0, |show| show.slide + 1), cx);
        } else if !on && show.slide > 0 {
            self.leap(self.show.as_ref().map_or(0, |show| show.slide - 1), cx);
        }
    }

    pub fn leap(&mut self, to: usize, cx: &mut Context<Self>) {
        let Some(show) = &mut self.show else { return };
        let to = to.min(show.frames.len().saturating_sub(1));
        if to != show.slide {
            show.way = if to > show.slide { 1. } else { -1. };
            (show.slide, show.down, show.fresh, show.black, show.turned) = (to, 0., true, false, Instant::now());
            show.trail.clear();
            self.over = super::hover::Over::Nothing;
            cx.notify();
        }
    }

    pub(super) fn show_wheel(&mut self, by: f32, cx: &mut Context<Self>) {
        let (page, z) = (self.area.size.height.as_f32() / self.view.zoom, self.view.zoom);
        let Some(show) = &mut self.show else { return };
        let over = show.frames.get(show.slide).map_or(0., |frame| frame.high() + page * 0.16 - page);
        let new = (show.down - by / z).clamp(0., over.max(0.));
        if over > 0. && (new - show.down).abs() > 0.5 {
            (show.down, show.wheel) = (new, (0., Instant::now()));
            return cx.notify();
        }
        let old = if show.wheel.1.elapsed() < Duration::from_millis(350) { show.wheel.0 } else { 0. };
        show.wheel.0 = old + by;
        if show.wheel.0.abs() >= 50. && show.turned.elapsed() > Duration::from_millis(250) {
            show.wheel.0 = 0.;
            self.turn(by < 0., cx);
        }
    }

    pub(super) fn stir(&mut self, cx: &mut Context<Self>) {
        let rest = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        });
        if let Some(show) = &mut self.show {
            (show.moved, show.rest) = (Instant::now(), Some(rest));
            cx.notify();
        }
    }

    pub(super) fn band(&self, frame: &Frame) -> Bounds<Pixels> {
        let area = self.screen(&frame.grow(4.));
        let (top, bottom) = (area.top().max(self.area.top()), area.bottom().min(self.area.bottom()));
        Bounds::new(gpui::point(self.area.left(), top), gpui::size(self.area.size.width, (bottom - top).max(px(0.))))
    }
}
