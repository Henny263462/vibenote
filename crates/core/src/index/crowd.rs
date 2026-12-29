const WIDE: f32 = 0.81;
const DEEPEST: usize = 26;

#[derive(Clone, Copy, Default)]
struct Cell {
    middle: [f32; 2],
    weight: f32,
    children: [u32; 4],
    leaf: bool,
}

pub struct Crowd {
    cells: Vec<Cell>,
    corner: [f32; 2],
    side: f32,
}

impl Crowd {
    pub fn new(spots: impl Iterator<Item = ([f32; 2], f32)> + Clone) -> Self {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (at, _) in spots.clone() {
            for axis in 0..2 {
                low[axis] = low[axis].min(at[axis]);
                high[axis] = high[axis].max(at[axis]);
            }
        }
        let side = (high[0] - low[0]).max(high[1] - low[1]).max(1.) * 1.001;
        let mut crowd = Self { cells: vec![Cell::default()], corner: low, side };
        for (at, weight) in spots {
            crowd.add(at, weight);
        }
        crowd
    }

    fn quarter(at: [f32; 2], corner: &mut [f32; 2], side: f32) -> usize {
        let mut index = 0;
        for axis in 0..2 {
            if at[axis] >= corner[axis] + side {
                corner[axis] += side;
                index |= 1 << axis;
            }
        }
        index
    }

    fn child(&mut self, cell: usize, quarter: usize) -> usize {
        if self.cells[cell].children[quarter] == 0 {
            self.cells[cell].children[quarter] = self.cells.len() as u32;
            self.cells.push(Cell::default());
        }
        self.cells[cell].children[quarter] as usize
    }

    fn add(&mut self, at: [f32; 2], weight: f32) {
        let (mut cell, mut corner, mut side) = (0, self.corner, self.side);
        for depth in 0..=DEEPEST {
            let now = self.cells[cell];
            if now.weight == 0. {
                self.cells[cell] = Cell { middle: at, weight, leaf: true, ..now };
                return;
            }
            let sum = now.weight + weight;
            let middle = [0, 1].map(|axis| (now.middle[axis] * now.weight + at[axis] * weight) / sum);
            (self.cells[cell].middle, self.cells[cell].weight) = (middle, sum);
            if depth == DEEPEST {
                return;
            }
            side /= 2.;
            if now.leaf {
                self.cells[cell].leaf = false;
                let quarter = Self::quarter(now.middle, &mut corner.clone(), side);
                let below = self.child(cell, quarter);
                self.cells[below] = Cell { middle: now.middle, weight: now.weight, leaf: true, ..Cell::default() };
            }
            let quarter = Self::quarter(at, &mut corner, side);
            cell = self.child(cell, quarter);
        }
    }

    pub fn push(&self, at: [f32; 2]) -> [f32; 2] {
        let mut out = [0.; 2];
        let mut open = vec![(0usize, self.side)];
        while let Some((index, side)) = open.pop() {
            let cell = &self.cells[index];
            if cell.weight == 0. {
                continue;
            }
            let (x, y) = (at[0] - cell.middle[0], at[1] - cell.middle[1]);
            let far = x * x + y * y;
            if cell.leaf || side * side < far * WIDE {
                if far > 0. {
                    let force = cell.weight / far.max(25.);
                    out = [out[0] + x * force, out[1] + y * force];
                }
                continue;
            }
            open.extend(cell.children.iter().filter(|child| **child != 0).map(|child| (*child as usize, side / 2.)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_close_to_the_exact_push() {
        let spots: Vec<([f32; 2], f32)> = (0..400).map(|n| ([(n * 37 % 211) as f32, (n * 53 % 197) as f32], 1. + (n % 3) as f32)).collect();
        let crowd = Crowd::new(spots.iter().copied());
        for (at, _) in spots.iter().step_by(17) {
            let near = crowd.push(*at);
            let exact = spots.iter().fold([0.; 2], |sum: [f32; 2], (other, weight)| {
                let (x, y) = (at[0] - other[0], at[1] - other[1]);
                let far = x * x + y * y;
                let force = if far > 0. { weight / far.max(25.) } else { 0. };
                [sum[0] + x * force, sum[1] + y * force]
            });
            let size = exact[0].hypot(exact[1]).max(4.);
            assert!((near[0] - exact[0]).hypot(near[1] - exact[1]) < size * 0.25, "{near:?} {exact:?}");
        }
    }

    #[test]
    fn stands_many_in_one_place() {
        let crowd = Crowd::new((0..500).map(|_| ([3., 3.], 1.)));
        assert!(crowd.push([4., 3.])[0] > 0.);
    }
}
