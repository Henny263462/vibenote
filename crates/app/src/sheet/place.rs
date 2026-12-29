use super::{Chunk, Deco, Shaped, Sheet};
use gpui::{Bounds, Pixels, Point, point, px, size};
use std::ops::Range;
use vibenote_core::markdown::{Align, Target};

impl Shaped {
    pub fn settle(&mut self) {
        if self.align == Align::Left {
            return;
        }
        let runs = self.line.runs();
        let edges = self.line.wrap_boundaries().iter().map(|edge| runs[edge.run_ix].glyphs[edge.glyph_ix].position.x);
        let mut start = px(0.);
        for end in edges.chain([self.line.unwrapped_layout.width]) {
            let (wide, rest) = (end - start, self.size.width - (end - start));
            self.rows.push((if self.align == Align::Center { rest / 2. } else { rest }, wide));
            start = end;
        }
    }

    fn row(&self, y: Pixels) -> (Pixels, Pixels) {
        let row = ((y / self.high).max(0.) as usize).min(self.rows.len().saturating_sub(1));
        self.rows.get(row).copied().unwrap_or((px(0.), self.size.width))
    }

    pub fn shown(&self, src: usize) -> usize {
        let part = self.parts.iter().find(|part| part.src.start <= src && src < part.src.end);
        match part {
            Some(part) if part.whole || part.shown.is_empty() => part.shown.start,
            Some(part) => part.shown.start + src - part.src.start,
            None => self.line.len(),
        }
    }

    pub fn source(&self, shown: usize) -> usize {
        for part in &self.parts {
            if part.shown.is_empty() || shown > part.shown.end {
                continue;
            }
            let into = shown - part.shown.start.min(shown);
            return match part.whole {
                true if into * 2 < part.shown.len() => part.src.start,
                true => part.src.end,
                false => part.src.start + into,
            };
        }
        self.parts.last().map_or(0, |part| part.src.end)
    }

    pub fn spot(&self, shown: usize) -> Point<Pixels> {
        let spot = self.line.position_for_index(shown, self.high).unwrap_or_default();
        point(spot.x + self.row(spot.y + self.high / 2.).0, spot.y)
    }

    pub(super) fn index(&self, at: Point<Pixels>) -> Option<usize> {
        self.line.index_for_position(point(at.x - self.row(at.y).0, at.y), self.high).ok()
    }

    pub fn bars(&self, range: Range<usize>, more: Pixels) -> Vec<Bounds<Pixels>> {
        let (mut from, to) = (self.spot(range.start), self.spot(range.end));
        let next = self.line.text.get(range.start..).and_then(|rest| rest.chars().next()).map(|first| range.start + first.len_utf8());
        if next.filter(|next| *next <= range.end).is_some_and(|next| self.spot(next).y > from.y) {
            from = point(self.row(from.y + self.high * 1.5).0, from.y + self.high);
        }
        let mut out = Vec::new();
        let mut y = from.y;
        while y <= to.y + px(0.5) {
            let (start, wide) = self.row(y + self.high / 2.);
            let left = if y == from.y { from.x } else { start };
            let last = y + self.high > to.y + px(0.5);
            let right = if last { to.x + more } else { start + wide };
            if right > left {
                out.push(Bounds::new(point(left, y), size(right - left, self.high)));
            }
            y += self.high;
        }
        out
    }

    fn near(&self, at: Point<Pixels>) -> usize {
        let last = self.high * (self.line.wrap_boundaries().len() as f32 + 0.5);
        let y = at.y.clamp(px(0.), last);
        let at = point((at.x - self.row(y).0).max(px(0.)), y);
        match self.line.closest_index_for_position(at, self.high) {
            Ok(index) | Err(index) => index,
        }
    }
}

impl Chunk {
    pub fn caret(&self, src: usize) -> Bounds<Pixels> {
        let Some(text) = &self.text else { return Bounds::new(self.area.origin, size(px(1.), self.area.size.height)) };
        let spot = text.spot(text.shown(src - self.src.start));
        Bounds::new(self.area.origin + spot, size(px(1.), text.high))
    }

    fn nearest(&self, at: Point<Pixels>) -> usize {
        match &self.text {
            Some(text) => (self.src.start + text.source(text.near(at - self.area.origin))).min(self.src.end),
            None => self.src.start,
        }
    }
}

impl Sheet {
    pub fn reach(&self) -> Pixels {
        let words = self.own().filter_map(|chunk| {
            let text = chunk.text.as_ref()?;
            Some(if text.align == Align::Left { chunk.area.left() + text.size.width } else { chunk.area.right() })
        });
        let decos = self.decos.iter().map(|deco| match deco {
            Deco::Picture { area, .. } if area.left() > px(1.) => area.right() + area.left(),
            _ => deco.area().right(),
        });
        words.chain(decos).fold(px(0.), Pixels::max)
    }

    fn own(&self) -> impl DoubleEndedIterator<Item = &Chunk> {
        self.chunks.iter().filter(|chunk| chunk.src.start != usize::MAX)
    }

    pub fn chunk(&self, src: usize) -> Option<&Chunk> {
        let holds = |chunk: &&Chunk| chunk.src.start <= src && src <= chunk.src.end;
        self.own().find(holds).or_else(|| self.own().rev().find(|chunk| chunk.src.start <= src)).or(self.own().next())
    }

    pub fn caret(&self, src: usize) -> Bounds<Pixels> {
        match self.chunk(src) {
            Some(chunk) => chunk.caret(src.clamp(chunk.src.start, chunk.src.end)),
            None => Bounds::new(Point::default(), size(px(1.), px(24.))),
        }
    }

    fn lane(&self, at: Point<Pixels>) -> Option<Bounds<Pixels>> {
        let near = self.lanes.iter().filter(|lane| lane.top() <= at.y && at.y < lane.bottom());
        let far = |lane: &Bounds<Pixels>| (lane.left() - at.x).max(at.x - lane.right()).max(px(0.)).as_f32();
        near.min_by(|a, b| (far(a), a.size.width.as_f32()).partial_cmp(&(far(b), b.size.width.as_f32())).unwrap_or(std::cmp::Ordering::Equal))
            .copied()
    }

    pub fn at(&self, spot: Point<Pixels>) -> usize {
        let lane = self.lane(spot);
        let gap = |chunk: &Chunk| {
            let (area, zero) = (chunk.area, px(0.));
            let y = (area.top() - spot.y).max(spot.y - area.bottom()).max(zero);
            let x = (area.left() - spot.x).max(spot.x - area.right()).max(zero);
            (y.as_f32(), x.as_f32())
        };
        let order = |a: &&Chunk, b: &&Chunk| gap(a).partial_cmp(&gap(b)).unwrap_or(std::cmp::Ordering::Equal);
        let within = |chunk: &&Chunk| lane.is_none_or(|lane| lane.contains(&chunk.area.center()));
        self.own().filter(within).min_by(order).map_or(0, |chunk| chunk.nearest(spot))
    }

    pub fn step(&self, src: usize, down: bool, goal: Pixels) -> Option<usize> {
        let caret = self.caret(src);
        let here = self.chunk(src)?;
        let next = if down { caret.bottom() + caret.size.height / 2. } else { caret.top() - caret.size.height / 2. };
        if here.text.is_some() && here.area.top() <= next && next < here.area.bottom() {
            return Some(here.nearest(point(goal, next)));
        }
        let beyond = |chunk: &&Chunk| if down { chunk.area.top() >= caret.bottom() - px(1.) } else { chunk.area.bottom() <= caret.top() + px(1.) };
        let away = |chunk: &Chunk| {
            let y = if down { chunk.area.top() - caret.bottom() } else { caret.top() - chunk.area.bottom() };
            let x = (chunk.area.left() - goal).max(goal - chunk.area.right()).max(px(0.));
            (y.as_f32().round(), x.as_f32())
        };
        let order = |a: &&Chunk, b: &&Chunk| away(a).partial_cmp(&away(b)).unwrap_or(std::cmp::Ordering::Equal);
        let lane = self.lanes.iter().rev().find(|lane| lane.contains(&here.area.center()));
        let inside = |chunk: &&Chunk| lane.is_some_and(|lane| lane.contains(&chunk.area.center()));
        let beside = |chunk: &&Chunk| lane.is_some_and(|lane| lane.top() <= chunk.area.center().y && chunk.area.center().y < lane.bottom());
        let own = self.own().filter(beyond).filter(inside).min_by(order);
        let mut chunk = own.or_else(|| self.own().filter(beyond).filter(|chunk| !beside(chunk)).min_by(order))?;
        if own.is_none()
            && let Some(lane) = self.lane(point(goal, chunk.area.center().y))
        {
            chunk = self.own().filter(beyond).filter(|chunk| lane.contains(&chunk.area.center())).min_by(order).unwrap_or(chunk);
        }
        let y = if down { chunk.area.top() + px(2.) } else { chunk.area.bottom() - px(2.) };
        Some(chunk.nearest(point(goal, y)))
    }

    pub fn rects(&self, range: Range<usize>) -> Vec<Bounds<Pixels>> {
        let mut out = Vec::new();
        for chunk in self.own().filter(|chunk| chunk.src.start <= range.end && range.start <= chunk.src.end) {
            let Some(text) = &chunk.text else {
                if range.start <= chunk.src.start && chunk.src.end <= range.end {
                    out.push(chunk.area);
                }
                continue;
            };
            let from = text.shown(range.start.max(chunk.src.start) - chunk.src.start);
            let to = text.shown(range.end.min(chunk.src.end) - chunk.src.start);
            let more = if range.end > chunk.src.end { text.high * 0.25 } else { px(0.) };
            out.extend(text.bars(from..to, more).into_iter().map(|area| Bounds::new(chunk.area.origin + area.origin, area.size)));
        }
        out
    }

    pub fn seen(&self, from: Pixels, to: Pixels) -> Range<usize> {
        let seen = || self.own().filter(|chunk| chunk.area.top() < to && chunk.area.bottom() > from);
        seen().map(|chunk| chunk.src.start).min().unwrap_or(0)..seen().map(|chunk| chunk.src.end).max().unwrap_or(0)
    }

    pub fn target(&self, spot: Point<Pixels>) -> Option<Target> {
        let chunk = self.chunks.iter().find(|chunk| chunk.area.contains(&spot))?;
        let text = chunk.text.as_ref()?;
        let shown = text.index(spot - chunk.area.origin)?;
        text.targets.iter().find(|(range, _)| range.contains(&shown)).map(|(_, target)| target.clone())
    }
}
