use super::axes::Cross;
use super::brush::{Brush, Ink};
use super::live::Focus;
use super::tip::Row;
use gpui::{Bounds, Pixels, Point, point, px};
use std::f32::consts::{PI, TAU};
use vibenote_core::calc::{Value, comma};
use vibenote_core::chart::{Data, Kind, Scale, Trait};

fn around(center: Point<Pixels>, radius: Pixels, angle: f32) -> Point<Pixels> {
    point(center.x + radius * angle.cos(), center.y + radius * angle.sin())
}

fn arc(center: Point<Pixels>, radius: Pixels, from: f32, to: f32) -> Vec<Point<Pixels>> {
    let steps = (((to - from).abs() * radius.as_f32() / 3.).ceil() as usize).clamp(2, 240);
    (0..=steps).map(|step| around(center, radius, from + (to - from) * step as f32 / steps as f32)).collect()
}

fn percent(share: f64) -> String {
    vibenote_core::sheet::format(Some(if share < 0.1 { "0.0 %" } else { "0 %" }), &Value::Number(share), comma())
}

impl Brush<'_> {
    pub fn pie(&mut self, data: &Data, plot: Bounds<Pixels>, over: Option<usize>) {
        let sizes: Vec<f64> = self.live.values[0].iter().zip(&self.live.show).map(|(value, show)| value.max(0.) * *show as f64).collect();
        let sum = sizes.iter().sum::<f64>().max(f64::MIN_POSITIVE);
        let center = plot.center();
        let radius = (plot.size.width.min(plot.size.height) / 2. - self.px(8.)).max(px(10.));
        let ring = self.figure.plan.kind == Kind::Donut;
        let hole = if ring { radius * 0.62 } else { px(0.) };
        let turn = TAU * self.live.open;
        let mut from = -PI / 2.;
        let slices: Vec<(f32, f32)> = sizes
            .iter()
            .map(|size| {
                let start = from;
                from += turn * (*size / sum) as f32;
                (start, from)
            })
            .collect();
        let hit = self.mouse.filter(|_| over.is_none()).and_then(|mouse| {
            let (x, y) = ((mouse.x - center.x).as_f32(), (mouse.y - center.y).as_f32());
            let angle = (y.atan2(x) + PI / 2.).rem_euclid(TAU) - PI / 2.;
            let far = px(x.hypot(y));
            (far < radius + self.px(6.) && far > hole).then(|| slices.iter().position(|slice| slice.0 <= angle && angle < slice.1)).flatten()
        });
        let focus = hit.or(over.filter(|part| !self.live.is_hidden(*part)));
        self.live.point_at(focus.map(|row| Focus { row, series: None }), focus);
        for (row, (start, end)) in slices.iter().enumerate().filter(|(_, slice)| slice.1 - slice.0 > 0.0005) {
            let middle = (start + end) / 2.;
            let whole = end - start > TAU - 0.01;
            let push = if whole { px(0.) } else { self.px(6.) * self.live.glow[row] };
            let place = around(center, push, middle);
            let mut spots = arc(place, radius, *start, *end);
            if ring {
                spots.extend(arc(place, hole, *end, *start));
            } else if !whole {
                spots.push(place);
            }
            let color = self.figure.color(row, self.c.dark);
            let color = color.opacity(0.45 + 0.55 * self.live.dim[row]);
            self.shape(&spots, color);
            if !whole {
                for angle in [*start, *end] {
                    self.stroke(&[around(place, hole, angle), around(place, radius + self.px(1.), angle)], 2., self.c.panel.into());
                }
            }
            self.slice_label(
                data,
                row,
                sizes[row] / sum,
                around(place, (radius + hole) / 2. * if ring { 1. } else { 1.24 }, middle),
                radius - hole,
                end - start,
            );
        }
        let named = focus.or_else(|| (sizes.len() == 1).then_some(0));
        if ring {
            let (value, name) = match named {
                Some(row) => (data.series[0].values[row].unwrap_or_default(), data.labels[row].clone()),
                None => (self.visible().iter().filter_map(|row| data.series[0].values[*row]).sum(), data.series[0].name.clone()),
            };
            let strong = Ink { size: 20., weight: 700., color: self.c.text.into() };
            let line = self.fitting(&data.say(0, value), strong, hole * 1.7);
            self.write(&line, center - point(px(0.), self.px(8.)), 0.5);
            let line = self.fitting(&name, Ink { size: 12., ..self.low() }, hole * 1.6);
            self.write(&line, center + point(px(0.), self.px(13.)), 0.5);
        }
        if let (Some(row), Some(mouse)) = (hit, self.mouse) {
            let value = data.series[0].values[row].unwrap_or_default();
            let color = self.figure.color(row, self.c.dark);
            let rows = [Row { color, value: data.say(0, value), name: percent(sizes[row] / sum) }];
            self.tip(&data.labels[row], &rows, mouse);
        }
    }

    fn slice_label(&mut self, data: &Data, row: usize, share: f64, at: Point<Pixels>, room: Pixels, sweep: f32) {
        if self.live.open < 0.98 || sweep < 0.3 {
            return;
        }
        let color = self.on(self.figure.color(row, self.c.dark));
        let text = if self.figure.plan.has(Trait::Labels) { data.say(0, data.series[0].values[row].unwrap_or_default()) } else { percent(share) };
        let line = self.line(&text, Ink { size: 12., weight: 650., color });
        if line.width() < room * 0.95 {
            self.write(&line, at, 0.5);
        }
        if self.figure.plan.has(Trait::Plain) && self.figure.plan.kind == Kind::Pie && sweep > 0.7 {
            let line = self.fitting(&data.labels[row], Ink { size: 11., weight: 500., color }, room * 0.8);
            self.write(&line, at + point(px(0.), self.px(14.)), 0.5);
        }
    }

    pub fn net(&mut self, data: &Data, plot: Bounds<Pixels>, over: Option<usize>) {
        let count = data.labels.len().max(3);
        let center = plot.center() + point(px(0.), self.px(4.));
        let radius = (plot.size.width.min(plot.size.height) / 2. - self.px(24.)).max(px(10.));
        let most = self.visible().iter().flat_map(|series| data.series[*series].values.iter().flatten()).fold(0_f64, |most, value| most.max(*value));
        let scale = Scale::new(0., most, 4, true);
        let (_, high) = self.live.range(0., scale.to);
        let cross = Cross { plot, low: 0., high, flat: false, rows: count };
        let angle = |row: usize| -PI / 2. + TAU * row as f32 / count as f32;
        let far = |value: f64| radius * ((value.max(0.) / cross.high.max(f64::MIN_POSITIVE)) as f32).min(1.1);
        for tick in scale.ticks().into_iter().skip(1) {
            let ring: Vec<_> = (0..=count).map(|row| around(center, far(tick), angle(row % count))).collect();
            self.stroke(&ring, 1., self.c.line.into());
        }
        for (row, label) in data.labels.iter().enumerate() {
            let end = around(center, radius, angle(row));
            self.stroke(&[center, end], 1., self.c.line.into());
            let side = angle(row).cos();
            let anchor = if side > 0.2 {
                0.
            } else if side < -0.2 {
                1.
            } else {
                0.5
            };
            let on = self.live.focus.is_some_and(|focus| focus.row == row);
            let ink = Ink { color: if on { self.c.text } else { self.c.mid }.into(), ..self.low() };
            let line = self.fitting(label, ink, self.px(130.));
            self.write(&line, around(center, radius + self.px(12.), angle(row)), anchor);
        }
        let focus = self.mouse.filter(|_| over.is_none()).and_then(|mouse| {
            let (x, y) = ((mouse.x - center.x).as_f32(), (mouse.y - center.y).as_f32());
            let part = (y.atan2(x) + PI / 2.).rem_euclid(TAU) / TAU * count as f32;
            (px(x.hypot(y)) < radius + self.px(20.)).then_some(part.round() as usize % count).filter(|row| *row < data.labels.len())
        });
        self.live.point_at(focus.map(|row| Focus { row, series: None }), over);
        for series in 0..data.series.len() {
            let show = self.live.show[series];
            let color = self.color(series);
            let color = color.opacity(color.a * show);
            let mut spots: Vec<_> = (0..data.labels.len()).map(|row| around(center, far(self.live.values[series][row]), angle(row))).collect();
            self.shape(&spots, color.opacity(color.a * 0.12));
            for (row, spot) in spots.iter().enumerate() {
                let glow = self.live.glow[row];
                if show > 0. && (glow > 0.05 || self.figure.plan.has(Trait::Points)) {
                    self.dot(*spot, self.px(3.6 + 1.6 * glow), color);
                }
            }
            spots.extend(spots.first().copied());
            self.stroke(&spots, 2.2, color);
        }
        if let (Some(row), Some(mouse)) = (focus, self.mouse) {
            let rows = self.visible().into_iter().filter_map(|series| {
                let value = data.series[series].values[row]?;
                Some(Row { color: self.figure.color(series, self.c.dark), value: data.say(series, value), name: data.series[series].name.clone() })
            });
            let rows: Vec<Row> = rows.collect();
            self.tip(&data.labels[row], &rows, mouse);
        }
    }
}
