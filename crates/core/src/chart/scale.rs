#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub from: f64,
    pub to: f64,
    pub step: f64,
}

impl Scale {
    pub fn new(low: f64, high: f64, count: usize, zero: bool) -> Self {
        let (mut low, mut high) = if low.is_finite() && high.is_finite() { (low.min(high), low.max(high)) } else { (0., 1.) };
        if zero {
            (low, high) = (low.min(0.), high.max(0.));
        }
        if high - low < f64::EPSILON * high.abs().max(1.) * 8. {
            let by = if high == 0. { 1. } else { high.abs() * 0.5 };
            (low, high) = if zero && low >= 0. { (0., high + by) } else { (low - by, high + by) };
        }
        let rough = (high - low) / count.max(1) as f64;
        let size = 10_f64.powf(rough.log10().floor());
        let step = [1., 2., 2.5, 5., 10.].into_iter().map(|part| part * size).find(|step| *step >= rough * 0.999).unwrap_or(size * 10.);
        Self { from: (low / step + 1e-9).floor() * step, to: (high / step - 1e-9).ceil() * step, step }
    }

    pub fn airy(low: f64, high: f64) -> (f64, f64) {
        let by = (high - low) * 0.04;
        if high > low { (if low >= 0. { (low - by).max(0.) } else { low - by }, high + by) } else { (low, high) }
    }

    pub fn ticks(&self) -> Vec<f64> {
        let count = ((self.to - self.from) / self.step).round() as i64;
        (0..=count.min(40))
            .map(|index| self.from + self.step * index as f64)
            .map(|tick| if tick.abs() < self.step * 1e-6 { 0. } else { tick })
            .collect()
    }

    pub fn share(&self, value: f64) -> f32 {
        ((value - self.from) / (self.to - self.from)) as f32
    }

    pub fn places(&self) -> usize {
        (0..8)
            .find(|places| {
                let grown = self.step * 10_f64.powi(*places);
                (grown - grown.round()).abs() < 1e-6 * grown.max(1.)
            })
            .unwrap_or(8) as usize
    }
}
