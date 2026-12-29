use super::lay::Lay;
use super::shape::{Cast, Mode};
use super::{Act, Deco};
use crate::chart::Figure;
use gpui::{Bounds, point, px, size};
use std::ops::Range;
use std::rc::Rc;
use vibenote_core::chart::{Data, Plan, charts};
use vibenote_core::markdown::{Block, Line};

impl Lay<'_, '_> {
    pub fn math(&mut self, lines: &[Line], whole: Range<usize>) {
        let text = &self.text[whole.clone()];
        let inner = text.trim().trim_start_matches("$$").trim_end_matches("$$");
        let start = self.y;
        self.formula(if lines.len() > 1 { inner } else { text });
        let high = self.y - start;
        self.y = start;
        self.widget(whole, high);
    }

    pub fn chart(&mut self, lines: &[Line], whole: Range<usize>) {
        let found = charts(self.text);
        let Some(nth) = found.iter().position(|chart| chart.whole.start == whole.start) else { return self.raw(lines, "", true) };
        let plan = Plan::read(&self.text[found[nth].inner.clone()]);
        let data = Data::grid(&plan, self.text, whole.start).map(|grid| Data::new(&plan, &grid));
        let figure = Figure { plan, data, nth };
        if self.active(&whole) {
            self.raw(lines, "", true);
        }
        let top = self.y + self.desk.px(6.);
        let high = self.desk.px(figure.high());
        let area = Bounds::new(point(px(0.), top), size(self.width, high));
        self.decos.push(Deco::Hot { area, act: Act::Chart(nth, whole.start) });
        self.decos.push(Deco::Chart { area, figure: Rc::new(figure) });
        if self.active(&whole) {
            self.y = area.bottom() + self.desk.px(8.);
        } else {
            self.widget(whole, high + self.desk.px(14.));
        }
    }

    pub fn diagram(&mut self, lines: &[Line], whole: Range<usize>) {
        let active = self.active(&whole);
        if active {
            self.raw(lines, "", true);
        }
        let last = &lines[lines.len() - 1];
        let end = if lines.len() > 1 && matches!(last.block, Block::Fence { .. }) { last.range.start } else { last.range.end };
        let inner = self.text.get(lines[0].range.end + 1..end).unwrap_or_default();
        let (top, c) = (self.y, self.desk.colors);
        match self.desk.pictures.diagram(inner, &c, self.desk.px(1.), self.width, self.desk.window) {
            Ok((image, area)) => {
                let left = ((self.width - area.width) / 2.).max(px(0.)).round();
                self.decos.push(Deco::Picture { area: Bounds::new(point(left, (top + self.desk.px(6.)).round()), area), image });
                self.y += area.height + self.desk.px(12.);
            }
            Err(why) => self.wrong(&why),
        }
        if !active {
            let high = self.y - top;
            self.y = top;
            self.widget(whole, high);
        }
    }

    pub fn wrong(&mut self, why: &str) {
        let line = self.desk.label(why, Cast { size: 13., ..Cast::plain(self.desk.colors.danger.into()) });
        self.decos.push(Deco::Label { line: Box::new(line), at: point(px(0.), self.y), high: self.desk.px(24.) });
        self.y += self.desk.px(24.);
    }

    pub fn raw(&mut self, lines: &[Line], label: &str, active: bool) {
        let c = self.desk.colors;
        let (pad, start) = (self.desk.px(14.), self.y + self.desk.px(4.));
        self.y = start + self.desk.px(4.);
        let last = lines.len() - 1;
        for (index, line) in lines.iter().enumerate() {
            let edge = matches!(line.block, Block::Fence { .. } | Block::MathFence) || line.block == Block::Front && (index == 0 || index == last);
            let high = self.desk.px(if index == last && edge && !active { 8. } else { 21. });
            if edge && !active {
                if index == 0 && !label.is_empty() {
                    let line = self.desk.label(label, Cast { size: 11.5, weight: 550., mono: false, ..Cast::code(c.low.into()) });
                    self.decos.push(Deco::Label { line: Box::new(line), at: point(pad, self.y), high: self.desk.px(21.) });
                }
                self.y += high;
                continue;
            }
            let quiet = edge || line.block == Block::Front;
            let cast = Cast::code(if quiet { c.low.into() } else { c.text.into() });
            let mode = Mode::Raw;
            let shaped = self.desk.shape(&self.text[line.range.clone()], cast, Some(self.width - pad * 2.), mode);
            let high = shaped.size.height;
            self.put(line.range.clone(), point(pad, self.y), shaped, Some(self.width - pad * 2.));
            self.y += high;
        }
        self.y += self.desk.px(4.);
        let area = Bounds::new(point(px(0.), start), size(self.width, self.y - start));
        self.back(area, c.code.into());
        self.y += self.desk.px(4.);
    }
}
