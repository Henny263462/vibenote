use super::brush::Brush;
use super::live::Focus;
use super::tip::Row;
use gpui::{Bounds, Corners, Pixels, Point, ShapedLine, point, px, size};
use vibenote_core::chart::{Data, Kind, Scale, Trait};

pub struct Cross {
    pub plot: Bounds<Pixels>,
    pub low: f64,
    pub high: f64,
    pub flat: bool,
    pub rows: usize,
}

impl Cross {
    pub fn at(&self, value: f64) -> Pixels {
        let share = ((value - self.low) / (self.high - self.low).max(f64::MIN_POSITIVE)) as f32;
        if self.flat { self.plot.left() + self.plot.size.width * share } else { self.plot.bottom() - self.plot.size.height * share }
    }

    pub fn slot(&self) -> Pixels {
        (if self.flat { self.plot.size.height } else { self.plot.size.width }) / self.rows.max(1) as f32
    }

    pub fn middle(&self, row: usize) -> Pixels {
        (if self.flat { self.plot.top() } else { self.plot.left() }) + self.slot() * (row as f32 + 0.5)
    }

    pub fn band(&self, row: usize) -> Bounds<Pixels> {
        let (half, middle) = (self.slot() / 2., self.middle(row));
        if self.flat {
            Bounds::new(point(self.plot.left(), middle - half), size(self.plot.size.width, half * 2.))
        } else {
            Bounds::new(point(middle - half, self.plot.top()), size(half * 2., self.plot.size.height))
        }
    }

    fn row_at(&self, at: Point<Pixels>) -> Option<usize> {
        let (from, spot) = if self.flat { (self.plot.top(), at.y) } else { (self.plot.left(), at.x) };
        let inside = self.plot.dilate(px(6.)).contains(&at);
        inside.then(|| (((spot - from) / self.slot()).max(0.) as usize).min(self.rows.saturating_sub(1)))
    }
}

impl Brush<'_> {
    pub fn visible(&self) -> Vec<usize> {
        (0..self.live.show.len()).filter(|index| !self.live.is_hidden(*index)).collect()
    }

    fn reach(&self, data: &Data) -> (f64, f64) {
        let shown = self.visible();
        let rows = 0..data.labels.len();
        let value = |series: usize, row: usize| data.series[series].values[row];
        let sums = |row: usize| {
            let all = shown.iter().filter_map(|series| value(*series, row));
            all.fold((0., 0.), |(low, high): (f64, f64), value| if value < 0. { (low + value, high) } else { (low, high + value) })
        };
        let join = |(low, high): (f64, f64), (less, more): (f64, f64)| (low.min(less), high.max(more));
        let start = (f64::INFINITY, f64::NEG_INFINITY);
        if self.figure.stacks() {
            return rows.map(sums).fold(start, join);
        }
        shown.iter().flat_map(|series| rows.clone().filter_map(|row| value(*series, row))).map(|value| (value, value)).fold(start, join)
    }

    pub fn cross(&mut self, data: &Data, mut plot: Bounds<Pixels>, over: Option<usize>) {
        let kind = self.figure.plan.kind;
        let flat = kind == Kind::Bars;
        let (low, high) = self.reach(data);
        let most = high;
        let (low, high) = if kind == Kind::Scatter { Scale::airy(low, high) } else { (low, high) };
        let zero = !matches!(kind, Kind::Line | Kind::Scatter) || low >= 0. && low < high * 0.5;
        let long = if flat { plot.size.width / self.px(90.) } else { plot.size.height / self.px(48.) };
        let scale = Scale::new(low, high, (long as usize).clamp(2, 8), zero);
        let (low, high) = self.live.range(scale.from, scale.to);
        let ticks: Vec<(f64, ShapedLine)> =
            scale.ticks().into_iter().map(|tick| (tick, self.line(&data.tick(tick, scale.places()), self.low()))).collect();
        let names: Vec<ShapedLine> = match flat {
            true => data.labels.iter().map(|label| self.fitting(label, self.low(), plot.size.width * 0.3)).collect(),
            false => Vec::new(),
        };
        let widest = if flat { names.iter() } else { [].iter() }.map(|line| line.width()).fold(px(0.), Pixels::max);
        let widest = if flat { widest } else { ticks.iter().map(|tick| tick.1.width()).fold(px(0.), Pixels::max) };
        plot.origin.x += widest + self.px(10.);
        plot.size.width -= widest + self.px(10.);
        if flat || kind == Kind::Scatter {
            plot.size.width -= self.px(18.);
        }
        if flat && self.figure.plan.has(Trait::Labels) && !data.series.is_empty() {
            plot.size.width -= self.line(&data.say(0, most), self.low()).width();
        }
        plot.size.height -= self.px(22.);
        if !flat {
            plot.origin.y += self.px(6.);
            plot.size.height -= self.px(6.);
        }
        let cross = Cross { plot, low, high, flat, rows: data.labels.len() };
        self.grid(&cross, &ticks);
        if kind == Kind::Scatter {
            return self.scatter(data, &cross, over);
        }
        let focus = self.mouse.filter(|_| over.is_none()).and_then(|mouse| cross.row_at(mouse)).map(|row| Focus { row, series: None });
        self.live.point_at(focus, over);
        if flat {
            let every = ((self.px(17.) / cross.slot()).ceil() as usize).max(1);
            for (row, name) in names.iter().enumerate().step_by(every) {
                self.write(name, point(plot.left() - self.px(10.), cross.middle(row)), 1.);
            }
        } else {
            self.names(&data.labels, &cross);
        }
        match kind {
            Kind::Line | Kind::Area => self.lines(data, &cross),
            _ => self.bars(data, &cross),
        }
        self.cross_tip(data, &cross);
    }

    fn grid(&mut self, cross: &Cross, ticks: &[(f64, ShapedLine)]) {
        let plot = cross.plot;
        let bare = self.figure.plan.has(Trait::Bare);
        for (tick, line) in ticks {
            let at = cross.at(*tick);
            let limit = if cross.flat { (plot.left(), plot.right()) } else { (plot.top(), plot.bottom()) };
            if at < limit.0 - px(1.) || at > limit.1 + px(1.) {
                continue;
            }
            let base = *tick == 0. || *tick == ticks[0].0 && ticks[0].0 > 0.;
            let at = at.round();
            let rule = if cross.flat {
                Bounds::new(point(at, plot.top()), size(px(1.), plot.size.height))
            } else {
                Bounds::new(point(plot.left(), at), size(plot.size.width, px(1.)))
            };
            if base || !bare {
                self.rect(rule, if base { self.c.track } else { self.c.line }.into(), Corners::default());
            }
            if cross.flat {
                self.write(line, point(at, plot.bottom() + self.px(13.)), 0.5);
            } else {
                self.write(line, point(plot.left() - self.px(10.), at), 1.);
            }
        }
    }

    pub fn names(&mut self, labels: &[String], cross: &Cross) {
        let most = labels.iter().map(|label| self.line(label, self.low()).width()).fold(px(0.), Pixels::max).min(self.px(110.));
        let slot = cross.slot();
        let every = (((most + self.px(10.)) / slot).ceil() as usize).max(1);
        let every = if every > 1 && most > slot * 1.6 && slot > self.px(44.) { 1 } else { every };
        for (row, label) in labels.iter().enumerate().step_by(every) {
            let line = self.fitting(label, self.low(), slot * every as f32 - self.px(6.));
            self.write(&line, point(cross.middle(row), cross.plot.bottom() + self.px(13.)), 0.5);
        }
    }

    fn cross_tip(&mut self, data: &Data, cross: &Cross) {
        let Some(focus) = self.live.focus.or_else(|| {
            let row = (0..self.live.glow.len()).max_by(|a, b| self.live.glow[*a].total_cmp(&self.live.glow[*b]))?;
            Some(Focus { row, series: None })
        }) else {
            return;
        };
        let rows: Vec<Row> = self
            .visible()
            .into_iter()
            .filter_map(|series| {
                let value = data.series[series].values[focus.row]?;
                Some(Row { color: self.figure.color(series, self.c.dark), value: data.say(series, value), name: data.series[series].name.clone() })
            })
            .collect();
        let mouse = self.mouse.unwrap_or(cross.plot.center());
        let middle = cross.middle(focus.row);
        let at = if cross.flat { point(mouse.x, middle) } else { point(middle, mouse.y) };
        self.tip(&data.labels[focus.row], &rows, at);
    }
}
