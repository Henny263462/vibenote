use super::axes::Cross;
use super::brush::{Brush, Ink};
use super::live::Focus;
use super::tip::Row;
use gpui::{Bounds, Corners, Pixels, Point, point, px, size};
use vibenote_core::chart::{Data, Kind, Scale, Trait};

type Spots = Vec<Point<Pixels>>;

pub fn soft(spots: &[Point<Pixels>]) -> Spots {
    if spots.len() < 3 {
        return spots.to_vec();
    }
    let at: Vec<(f32, f32)> = spots.iter().map(|spot| (spot.x.as_f32(), spot.y.as_f32())).collect();
    let slopes: Vec<f32> = at.windows(2).map(|two| (two[1].1 - two[0].1) / (two[1].0 - two[0].0).max(0.001)).collect();
    let mut lean = vec![slopes[0]];
    lean.extend(slopes.windows(2).map(|two| if two[0] * two[1] <= 0. { 0. } else { 2. * two[0] * two[1] / (two[0] + two[1]) }));
    lean.push(slopes[slopes.len() - 1]);
    let mut out = vec![spots[0]];
    for (index, two) in at.windows(2).enumerate() {
        let wide = two[1].0 - two[0].0;
        let steps = (wide / 4.).clamp(4., 40.) as usize;
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let (a, b) = (t * t, t * t * t);
            let y = (2. * b - 3. * a + 1.) * two[0].1
                + (b - 2. * a + t) * wide * lean[index]
                + (3. * a - 2. * b) * two[1].1
                + (b - a) * wide * lean[index + 1];
            out.push(point(px(two[0].0 + wide * t), px(y)));
        }
    }
    out
}

impl Brush<'_> {
    pub fn lines(&mut self, data: &Data, cross: &Cross) {
        let (stacked, area) = (self.figure.stacks(), self.figure.plan.kind == Kind::Area);
        let smooth = self.figure.plan.has(Trait::Smooth);
        let ground = cross.at(0_f64.clamp(cross.low, cross.high));
        if let Some(focus) = self.live.focus {
            let rule = Bounds::new(point(cross.middle(focus.row).round(), cross.plot.top()), size(px(1.), cross.plot.size.height));
            self.rect(rule, self.c.track.into(), Corners::default());
        }
        let mut under = vec![0.; cross.rows];
        let mut floor: Spots = (0..cross.rows).map(|row| point(cross.middle(row), ground)).collect();
        for series in 0..data.series.len() {
            let show = self.live.show[series];
            if show <= 0. {
                continue;
            }
            let color = self.color(series);
            let color = color.opacity(color.a * show);
            let mut runs: Vec<Vec<(usize, Point<Pixels>)>> = vec![Vec::new()];
            for (row, base) in under.iter_mut().enumerate() {
                let known = data.series[series].values[row].is_some() || stacked;
                if !known {
                    runs.push(Vec::new());
                    continue;
                }
                let value = self.live.values[series][row] * if stacked { show as f64 } else { 1. };
                *base = if stacked { *base + value } else { value };
                runs.last_mut().expect("run").push((row, point(cross.middle(row), cross.at(*base))));
            }
            for run in runs.iter().filter(|run| !run.is_empty()) {
                let spots: Spots = run.iter().map(|spot| spot.1).collect();
                let spots = if smooth { soft(&spots) } else { spots };
                if area && spots.len() > 1 {
                    let mut shape = spots.clone();
                    if stacked {
                        shape.extend(floor.iter().rev());
                    } else {
                        shape.extend([point(spots[spots.len() - 1].x, ground), point(spots[0].x, ground)]);
                    }
                    self.shape(&shape, color.opacity(color.a * if stacked { 0.4 } else { 0.13 }));
                }
                self.stroke(&spots, 2.2, color);
                if stacked {
                    floor = spots;
                }
                let all = self.figure.plan.has(Trait::Points) || run.len() == 1;
                for (row, spot) in run {
                    let glow = self.live.glow[*row];
                    if all || glow > 0.05 {
                        let base = if all { 3.8 } else { 0. };
                        self.dot(*spot, self.px(base + (5. - base) * glow), color);
                    }
                }
            }
            if self.figure.plan.has(Trait::Labels) {
                self.line_labels(data, series, runs.iter().flatten());
            }
        }
    }

    fn line_labels<'a>(&mut self, data: &Data, series: usize, run: impl Iterator<Item = &'a (usize, Point<Pixels>)>) {
        let mut free = px(f32::MIN);
        for (row, spot) in run {
            let Some(value) = data.series[series].values[*row] else { continue };
            let line = self.line(&data.say(series, value), Ink { size: 11., weight: 550., color: self.c.mid.into() });
            if spot.x - line.width() / 2. > free {
                self.write(&line, point(spot.x, spot.y - self.px(12.)), 0.5);
                free = spot.x + line.width() / 2. + self.px(6.);
            }
        }
    }

    pub fn scatter(&mut self, data: &Data, cross: &Cross, over: Option<usize>) {
        let (low, high) = data.places.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), place| (low.min(*place), high.max(*place)));
        let plot = cross.plot;
        let (low, high) = Scale::airy(low, high);
        let scale = Scale::new(low, high, ((plot.size.width / self.px(80.)) as usize).clamp(2, 9), low >= 0. && low < high * 0.4);
        let x = |value: f64| plot.left() + plot.size.width * scale.share(value);
        for tick in scale.ticks() {
            let plain = vibenote_core::calc::show((tick * 1e6).round() / 1e6, vibenote_core::calc::comma());
            let line = self.line(&plain, self.low());
            if !self.figure.plan.has(Trait::Bare) {
                self.rect(Bounds::new(point(x(tick).round(), plot.top()), size(px(1.), plot.size.height)), self.c.line.into(), Corners::default());
            }
            self.write(&line, point(x(tick), plot.bottom() + self.px(13.)), 0.5);
        }
        let mut spots = Vec::new();
        for series in 0..data.series.len() {
            for row in 0..cross.rows {
                if data.series[series].values[row].is_some() && self.live.show[series] > 0. {
                    spots.push((row, series, point(x(data.places[row]), cross.at(self.live.values[series][row]))));
                }
            }
        }
        let near = |at: Point<Pixels>| {
            let far = |spot: &Point<Pixels>| (spot.x - at.x).as_f32().hypot((spot.y - at.y).as_f32());
            let best = spots.iter().min_by(|a, b| far(&a.2).total_cmp(&far(&b.2)))?;
            (far(&best.2) < self.px(34.).as_f32()).then_some(*best)
        };
        let found = self.mouse.filter(|_| over.is_none()).and_then(near);
        self.live.point_at(found.map(|(row, series, _)| Focus { row, series: Some(series) }), over);
        for (row, series, spot) in &spots {
            let on = self.live.focus == Some(Focus { row: *row, series: Some(*series) });
            let radius = self.px(4.5 + if on { 2.5 * self.live.glow[*row] } else { 0. }) * self.live.show[*series];
            self.dot(*spot, radius, self.color(*series));
        }
        if let Some((row, series, spot)) = found {
            let color = self.figure.color(series, self.c.dark);
            let value = data.series[series].values[row].unwrap_or_default();
            let head = if data.series.len() > 1 { data.series[series].name.clone() } else { String::new() };
            let first = if self.figure.plan.x.is_empty() { "x".to_string() } else { self.figure.plan.x.clone() };
            let second = if head.is_empty() { data.series[series].name.clone() } else { "y".into() };
            let rows = [Row { color, value: data.labels[row].clone(), name: first }, Row { color, value: data.say(series, value), name: second }];
            self.tip(&head, &rows, spot);
        }
    }
}
