use super::Figure;
use gpui::{Bounds, Pixels, Point};
use std::time::Instant;

pub struct Live {
    pub values: Vec<Vec<f64>>,
    pub show: Vec<f32>,
    pub dim: Vec<f32>,
    pub glow: Vec<f32>,
    pub low: f64,
    pub high: f64,
    pub open: f32,
    pub tip: Option<Point<Pixels>>,
    pub seen: f32,
    pub hidden: u32,
    pub legend: Vec<(Bounds<Pixels>, usize)>,
    pub gear: Bounds<Pixels>,
    pub focus: Option<Focus>,
    pub moves: bool,
    pub stage: bool,
    kind: Option<vibenote_core::chart::Kind>,
    step: f32,
    last: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub row: usize,
    pub series: Option<usize>,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            values: Vec::new(),
            show: Vec::new(),
            dim: Vec::new(),
            glow: Vec::new(),
            low: 0.,
            high: 0.,
            open: 0.,
            tip: None,
            seen: 0.,
            hidden: 0,
            legend: Vec::new(),
            gear: Bounds::default(),
            focus: None,
            moves: false,
            stage: false,
            kind: None,
            step: 0.,
            last: Instant::now(),
        }
    }
}

impl Live {
    pub fn begin(&mut self, figure: &Figure, calm: bool) {
        let now = Instant::now();
        self.step = if calm { 9. } else { (now - self.last).as_secs_f32().min(0.05) };
        self.last = now;
        self.moves = false;
        let Some(data) = &figure.data else { return };
        if self.kind != Some(figure.plan.kind) {
            self.kind = Some(figure.plan.kind);
            (self.open, self.hidden) = (0., 0);
            self.values.clear();
            (self.low, self.high) = (0., 0.);
        }
        let rows = data.labels.len();
        let parts = if figure.plan.kind.is_round() { rows } else { data.series.len() };
        self.values.resize(data.series.len(), Vec::new());
        self.show.resize(parts, 1.);
        self.dim.resize(parts, 1.);
        self.glow.resize(rows, 0.);
        let pace = 1. - (-self.step * 8.).exp();
        for (own, series) in self.values.iter_mut().zip(&data.series) {
            own.resize(rows, 0.);
            let most = series.values.iter().flatten().fold(1e-9_f64, |most, value| most.max(value.abs()));
            for (value, target) in own.iter_mut().zip(&series.values) {
                let target = target.unwrap_or(0.);
                if (target - *value).abs() < most * 0.002 {
                    *value = target;
                } else {
                    *value += (target - *value) * pace as f64;
                    self.moves = true;
                }
            }
        }
        for index in 0..parts {
            let target = if self.is_hidden(index) { 0. } else { 1. };
            self.show[index] = self.ease(self.show[index], target, 12.);
        }
        self.open = self.ease(self.open, 1., 6.);
    }

    pub fn is_hidden(&self, index: usize) -> bool {
        self.hidden & (1 << index) != 0
    }

    pub fn toggle(&mut self, index: usize) {
        self.hidden ^= 1 << index;
        if self.hidden.count_ones() as usize >= self.show.len() {
            self.hidden = 0;
        }
    }

    pub fn ease(&mut self, now: f32, target: f32, speed: f32) -> f32 {
        if (target - now).abs() < 0.004 {
            return target;
        }
        self.moves = true;
        now + (target - now) * (1. - (-self.step * speed).exp())
    }

    pub fn range(&mut self, low: f64, high: f64) -> (f64, f64) {
        if self.low == self.high {
            (self.low, self.high) = (low, high);
        }
        let near = (high - low).abs() * 0.002;
        let pace = 1. - (-self.step as f64 * 10.).exp();
        for (own, target) in [(&mut self.low, low), (&mut self.high, high)] {
            if (*own - target).abs() < near {
                *own = target;
            } else {
                *own += (target - *own) * pace;
                self.moves = true;
            }
        }
        (self.low, self.high)
    }

    pub fn point_at(&mut self, focus: Option<Focus>, part: Option<usize>) {
        self.focus = focus;
        for row in 0..self.glow.len() {
            let target = if focus.is_some_and(|focus| focus.row == row) { 1. } else { 0. };
            self.glow[row] = self.ease(self.glow[row], target, 16.);
        }
        for index in 0..self.dim.len() {
            let target = if part.is_none_or(|part| part == index) { 1. } else { 0.25 };
            self.dim[index] = self.ease(self.dim[index], target, 14.);
        }
        self.seen = self.ease(self.seen, if focus.is_some() { 1. } else { 0. }, 18.);
        if self.seen == 0. {
            self.tip = None;
        }
    }

    pub fn glide(&mut self, to: Point<Pixels>) -> Point<Pixels> {
        let now = self.tip.unwrap_or(to);
        let x = self.ease_px(now.x, to.x);
        let y = self.ease_px(now.y, to.y);
        self.tip = Some(gpui::point(x, y));
        gpui::point(x, y)
    }

    fn ease_px(&mut self, now: Pixels, to: Pixels) -> Pixels {
        if (to - now).abs() < gpui::px(0.4) {
            return to;
        }
        self.moves = true;
        now + (to - now) * (1. - (-self.step * 20.).exp())
    }
}
