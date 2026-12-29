use super::axes::Cross;
use super::brush::{Brush, Ink};
use gpui::{Bounds, Corners, Pixels, point, px, size};
use vibenote_core::chart::{Data, Trait};

const THICK: f32 = 24.;
const GAP: f32 = 2.;

impl Brush<'_> {
    pub fn bars(&mut self, data: &Data, cross: &Cross) {
        let stacked = self.figure.stacks();
        let weight: f32 = if stacked { 1. } else { self.live.show.iter().sum::<f32>().max(0.001) };
        let gap = self.px(GAP);
        let thick = ((cross.slot() * 0.76 - gap * (weight - 1.).max(0.)) / weight).min(self.px(THICK)).max(px(1.));
        let total = thick * weight + gap * (weight - 1.).max(0.);
        for row in 0..cross.rows {
            let glow = self.live.glow[row];
            if glow > 0. {
                let band = cross.band(row);
                self.rect(band, gpui::Hsla::from(self.c.hover).opacity(0.55 * glow), Corners::all(self.px(5.)));
            }
            let mut at = cross.middle(row) - total / 2.;
            let (mut less, mut more) = (0., 0.);
            let shown = self.visible();
            let ends =
                |up: bool| shown.iter().rev().find(|series| data.series[**series].values[row].is_some_and(|value| value != 0. && (value > 0.) == up));
            let (top, bottom) = (ends(true).copied(), ends(false).copied());
            for series in 0..data.series.len() {
                let show = self.live.show[series];
                if show <= 0. {
                    continue;
                }
                let value = self.live.values[series][row] * if stacked { show as f64 } else { 1. };
                let base = if !stacked {
                    0.
                } else if value < 0. {
                    less
                } else {
                    more
                };
                let last = !stacked || Some(series) == if value < 0. { bottom } else { top };
                let wide = if stacked { thick } else { thick * show };
                self.bar(cross, at, wide, base, base + value, last, stacked && base != 0., self.color(series));
                if value < 0. {
                    less += value
                } else {
                    more += value
                }
                if !stacked {
                    self.bar_label(data, cross, series, row, at + wide / 2., wide, value);
                    at += wide + gap * show;
                }
            }
            if stacked && self.figure.plan.has(Trait::Labels) && more > 0. {
                let text = data.say(0, shown.iter().filter_map(|series| data.series[*series].values[row]).sum());
                self.end_label(&text, cross, cross.middle(row), more, cross.slot());
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bar(&mut self, cross: &Cross, at: Pixels, thick: Pixels, from: f64, to: f64, last: bool, apart: bool, color: gpui::Hsla) {
        let (from, to) = (cross.at(from.clamp(cross.low, cross.high)), cross.at(to));
        let gap = if apart { self.px(GAP).min((to - from).abs()) } else { px(0.) };
        let from = if to > from { from + gap } else { from - gap };
        let (low, high) = (from.min(to), from.max(to));
        let round = if last && !self.figure.plan.has(Trait::Sharp) { self.px(4.).min(thick / 2.).min(high - low) } else { px(0.) };
        let none = px(0.);
        let forward = to >= from;
        let (area, corners) = if cross.flat {
            let (left, right) = if forward { (none, round) } else { (round, none) };
            let corners = Corners { top_left: left, bottom_left: left, top_right: right, bottom_right: right };
            (Bounds::new(point(low, at), size(high - low, thick)), corners)
        } else {
            let (top, bottom) = if forward { (none, round) } else { (round, none) };
            let corners = Corners { top_left: top, top_right: top, bottom_left: bottom, bottom_right: bottom };
            (Bounds::new(point(at, low), size(thick, high - low)), corners)
        };
        if area.size.width > none && area.size.height > none {
            self.rect(area, color, corners);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bar_label(&mut self, data: &Data, cross: &Cross, series: usize, row: usize, middle: Pixels, thick: Pixels, now: f64) {
        let Some(value) = data.series[series].values[row].filter(|_| self.figure.plan.has(Trait::Labels) && self.live.show[series] > 0.9) else {
            return;
        };
        let room = if self.visible().len() < 2 { cross.slot() } else { thick + self.px(8.) };
        self.end_label(&data.say(series, value), cross, middle, now, room);
    }

    fn end_label(&mut self, text: &str, cross: &Cross, middle: Pixels, value: f64, room: Pixels) {
        let line = self.line(text, Ink { size: 11., weight: 550., color: self.c.mid.into() });
        let end = cross.at(value);
        if cross.flat {
            if room < self.px(13.) {
                return;
            }
            let outside = end + self.px(6.) + line.width() < self.area.right() - self.px(6.);
            if value >= 0. && outside {
                self.write(&line, point(end + self.px(6.), middle), 0.);
            } else if value < 0. {
                self.write(&line, point(end - self.px(6.), middle), 1.);
            }
        } else if line.width() <= room {
            let shift = if value < 0. { self.px(9.) } else { -self.px(9.) };
            self.write(&line, point(middle, end + shift), 0.5);
        }
    }
}
