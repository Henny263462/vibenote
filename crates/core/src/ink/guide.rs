use super::{Spot, far};

pub const CM: f32 = 96. / 2.54;
pub const LONG: f32 = 18. * CM;
pub const WIDE: f32 = 2.8 * CM;
pub const HALF: f32 = 8.25 * CM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ruler,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub kind: Kind,
    pub at: Spot,
    pub turn: f32,
    raw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    from: Spot,
    along: Spot,
    out: Spot,
    long: f32,
}

impl Edge {
    fn new(from: Spot, to: Spot) -> Self {
        let long = far(from, to).max(0.001);
        let along = [(to[0] - from[0]) / long, (to[1] - from[1]) / long];
        Self { from, along, out: [along[1], -along[0]], long }
    }

    fn parts(&self, spot: Spot) -> (f32, f32) {
        let by = [spot[0] - self.from[0], spot[1] - self.from[1]];
        (by[0] * self.along[0] + by[1] * self.along[1], by[0] * self.out[0] + by[1] * self.out[1])
    }

    pub fn put(&self, spot: Spot, gap: f32) -> Spot {
        let along = self.parts(spot).0.clamp(0., self.long);
        [0, 1].map(|side| self.from[side] + self.along[side] * along + self.out[side] * gap)
    }
}

impl Guide {
    pub fn new(kind: Kind, at: Spot) -> Self {
        Self { kind, at, turn: 0., raw: 0. }
    }

    pub fn place(&self, spot: Spot) -> Spot {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        [self.at[0] + spot[0] * cos - spot[1] * sin, self.at[1] + spot[0] * sin + spot[1] * cos]
    }

    pub fn outline(&self) -> Vec<Spot> {
        let own = match self.kind {
            Kind::Ruler => vec![[-LONG / 2., 0.], [LONG / 2., 0.], [LONG / 2., WIDE], [-LONG / 2., WIDE]],
            Kind::Square => vec![[-HALF, 0.], [HALF, 0.], [0., HALF]],
        };
        own.into_iter().map(|spot| self.place(spot)).collect()
    }

    fn edges(&self) -> Vec<Edge> {
        let spots = self.outline();
        (0..spots.len()).map(|index| Edge::new(spots[index], spots[(index + 1) % spots.len()])).collect()
    }

    pub fn holds(&self, spot: Spot) -> bool {
        self.edges().iter().all(|edge| edge.parts(spot).1 <= 0.)
    }

    pub fn near(&self, spot: Spot, outside: f32, inside: f32) -> Option<Edge> {
        let edges = self.edges().into_iter().filter_map(|edge| {
            let (along, out) = edge.parts(spot);
            let fits = (-inside..=outside).contains(&out) && (-outside..=edge.long + outside).contains(&along);
            fits.then_some((out.abs(), edge))
        });
        edges.min_by(|one, two| one.0.total_cmp(&two.0)).map(|(_, edge)| edge)
    }

    pub fn spin(&mut self, by: f32) {
        self.raw += by;
        let nice = (self.raw / 15.).round() * 15.;
        self.turn = if (self.raw - nice).abs() < 1. { nice } else { self.raw.round() };
    }

    pub fn spin_at(&mut self, by: f32, pivot: Spot) {
        let old = self.turn;
        self.spin(by);
        let (sin, cos) = (self.turn - old).to_radians().sin_cos();
        let arm = [self.at[0] - pivot[0], self.at[1] - pivot[1]];
        self.at = [pivot[0] + arm[0] * cos - arm[1] * sin, pivot[1] + arm[0] * sin + arm[1] * cos];
    }

    pub fn degrees(&self) -> i32 {
        (-self.turn).round().rem_euclid(180.) as i32
    }
}

pub fn angle(from: Spot, to: Spot) -> f32 {
    (to[1] - from[1]).atan2(to[0] - from[0]).to_degrees()
}

pub fn between(old: f32, new: f32) -> f32 {
    (new - old + 180.).rem_euclid(360.) - 180.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(one: Spot, two: Spot) -> bool {
        far(one, two) < 0.01
    }

    #[test]
    fn stays_under_the_pointer() {
        let mut guide = Guide::new(Kind::Ruler, [100., 100.]);
        let pointer = [100. + LONG * 0.4, 130.];
        for _ in 0..200 {
            guide.spin_at(1., pointer);
            assert!(guide.holds(pointer));
        }
        assert_eq!(guide.turn, 200.);
        let end = guide.place([LONG * 0.4, 30.]);
        assert!(far(end, pointer) < 0.1);
    }

    #[test]
    fn catches_the_pen_at_an_edge() {
        let ruler = Guide::new(Kind::Ruler, [100., 100.]);
        assert!(ruler.holds([100., 120.]) && !ruler.holds([100., 90.]));
        let edge = ruler.near([50., 92.], 16., 10.).unwrap();
        assert!(close(edge.put([70., 60.], 2.), [70., 98.]));
        assert!(close(edge.put([9000., 60.], 0.), [100. + LONG / 2., 100.]));
        assert!(ruler.near([100., 100. + WIDE / 2.], 16., 10.).is_none());
        assert!(ruler.near([100., 60.], 16., 10.).is_none());
        let low = ruler.near([100., 100. + WIDE + 5.], 16., 10.).unwrap();
        assert!(close(low.put([120., 0.], 1.), [120., 101. + WIDE]));
    }

    #[test]
    fn turns_in_whole_degrees() {
        let mut square = Guide::new(Kind::Square, [0., 0.]);
        assert!(square.holds([0., HALF - 5.]) && !square.holds([HALF - 5., HALF - 5.]));
        square.spin(-29.4);
        assert_eq!((square.turn, square.degrees()), (-30., 30));
        square.spin(-15.8);
        assert_eq!(square.turn, -45.);
        square.spin(-45.);
        assert_eq!(square.degrees(), 90);
        assert!(close(square.place([10., 0.]), [0., -10.]));
        assert_eq!(between(170., -170.), 20.);
    }
}
