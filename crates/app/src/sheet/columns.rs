use super::lay::Lay;
use super::shape::Cast;
use super::{Act, Chunk, Deco};
use gpui::{Bounds, Pixels, Point, point, px, size};
use vibenote_core::markdown::{Align, Block, Line, Wrap, lines, plain, spans};
use vibenote_lang::t;

const GAP: f32 = 24.;
const SLIM: f32 = 70.;

pub(super) type Mark = (usize, usize, usize, usize);

impl Lay<'_, '_> {
    pub(super) fn mark(&self) -> Mark {
        (self.chunks.len(), self.decos.len(), self.backs.len(), self.lanes.len())
    }

    fn shift(&mut self, from: Mark, by: Point<Pixels>) {
        self.chunks[from.0..].iter_mut().for_each(|chunk| chunk.area.origin += by);
        self.lanes[from.3..].iter_mut().for_each(|lane| lane.origin += by);
        for (list, from) in [(&mut self.decos, from.1), (&mut self.backs, from.2)] {
            let tail = list.split_off(from);
            list.extend(tail.into_iter().map(|deco| deco.moved(by)));
        }
    }

    pub(super) fn slide(&mut self, from: Mark) {
        if self.align == Align::Left {
            return;
        }
        let ends = |chunk: &Chunk| chunk.text.as_ref().map(|text| (chunk.area.left(), chunk.area.left() + text.size.width));
        let decos = self.decos[from.1..].iter().chain(&self.backs[from.2..]).filter(|deco| !matches!(deco, Deco::Hot { .. }));
        let decos = decos.map(|deco| (deco.area().left(), deco.area().right()));
        let all = self.chunks[from.0..].iter().filter_map(ends).chain(decos);
        let Some((left, right)) = all.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { return };
        let rest = self.width - (right - left);
        let new = if self.align == Align::Center { rest / 2. } else { rest };
        if rest > px(0.) {
            self.shift(from, point(new - left, px(0.)));
        }
    }

    pub(super) fn wrapped(&mut self, wrap: Wrap, inside: &[Line]) {
        match wrap {
            Wrap::Align(align) => {
                let old = std::mem::replace(&mut self.align, align);
                self.flow(inside);
                self.align = old;
            }
            Wrap::Columns => self.beside(inside),
            Wrap::Column(_) => self.flow(inside),
        }
    }

    fn beside(&mut self, inside: &[Line]) {
        let parts: Vec<(f32, &[Line])> = spans(inside)
            .into_iter()
            .filter(|span| span.up.is_none())
            .filter_map(
                |span| if let Wrap::Column(share) = span.wrap { Some((share as f32, &inside[span.lines.start + 1..span.lines.end])) } else { None },
            )
            .collect();
        let (gap, whole, first) = (self.desk.px(GAP), self.width, self.y + self.desk.px(4.));
        let sum: f32 = parts.iter().map(|part| part.0).sum();
        let room = whole - gap * parts.len().saturating_sub(1) as f32;
        if parts.iter().any(|part| room * (part.0 / sum) < self.desk.px(SLIM)) {
            return parts.into_iter().for_each(|(_, lines)| self.flow(lines));
        }
        let (mut x, mut bottom) = (px(0.), first);
        let mut lanes = Vec::new();
        for (share, lines) in &parts {
            let from = self.mark();
            (self.width, self.y) = (room * (share / sum), first);
            self.flow(lines);
            self.shift(from, point(x, px(0.)));
            lanes.push((x, self.width));
            bottom = bottom.max(self.y);
            x += self.width + gap;
        }
        (self.width, self.y) = (whole, bottom + self.desk.px(4.));
        for (index, (left, wide)) in lanes.into_iter().enumerate() {
            self.lanes.push(Bounds::new(point(left, first), size(wide, bottom - first)));
            if index > 0 && !self.desk.stage {
                let area = Bounds::new(point(left - (gap / 2.).round(), first), size(px(1.), bottom - first));
                self.decos.push(Deco::Fill { area, color: self.desk.colors.line.into(), round: px(0.) });
            }
        }
    }

    pub(super) fn contents(&mut self, left: Pixels) {
        let c = self.desk.colors;
        let found: Vec<(u8, usize, String)> = lines(self.text)
            .into_iter()
            .filter_map(|line| {
                if let Block::Heading(level) = line.block {
                    Some((level, line.content, plain(&self.text[line.content..line.range.end])))
                } else {
                    None
                }
            })
            .filter(|(_, _, title)| !title.trim().is_empty())
            .collect();
        let least = found.iter().map(|(level, ..)| *level).min().unwrap_or(1);
        let (pad, top, high) = (self.desk.px(14.), self.y + self.desk.px(4.), self.desk.px(25.));
        let room = self.width - left - pad * 2.;
        self.y = top + self.desk.px(8.);
        let small = Cast { size: 12., weight: 600., high: 22., ..Cast::plain(c.low.into()) };
        self.words(t("Contents"), small, point(left + pad, self.y), room);
        self.y += self.desk.px(24.);
        if found.is_empty() {
            let cast = Cast { size: 13.5, high: 25., ..Cast::plain(c.low.into()) };
            self.words(t("Headings of this page appear here"), cast, point(left + pad, self.y), room);
            self.y += high;
        }
        for (level, at, title) in found {
            let step = self.desk.px(16.) * (level - least) as f32;
            let color = if level == least { c.text } else { c.mid };
            let cast = Cast { size: 14., high: 25., weight: if level == least { 550. } else { 400. }, ..Cast::plain(color.into()) };
            let wide = self.words(title.trim(), cast, point(left + pad + step, self.y), room - step);
            self.decos.push(Deco::Hot { area: Bounds::new(point(left + pad + step, self.y), size(wide, high)), act: Act::Jump(at) });
            self.y += high;
        }
        self.y += self.desk.px(8.);
        self.back(Bounds::new(point(left, top), size(self.width - left, self.y - top)), c.code.into());
        self.y += self.desk.px(4.);
    }
}
