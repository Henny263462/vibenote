use super::Index;
use super::crowd::Crowd;
use std::collections::{BTreeMap, HashMap};

const CELL: f32 = 60.;
const GAP: f32 = 7.;
const PULL: f32 = 0.05;
const COLD: f32 = 0.012;

#[derive(Clone, Debug)]
pub struct Dot {
    pub path: String,
    pub title: String,
    pub links: usize,
    pub at: [f32; 2],
    speed: [f32; 2],
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub dots: Vec<Dot>,
    pub edges: Vec<(usize, usize)>,
    pub heat: f32,
}

impl Graph {
    pub fn new(index: &Index, old: &Graph) -> Self {
        let places: BTreeMap<&str, usize> = index.notes.keys().enumerate().map(|(place, path)| (path.as_str(), place)).collect();
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for (from, note) in index.notes.values().enumerate() {
            let to = note.links.iter().filter_map(|link| index.resolve(link, &note.path)).filter_map(|found| places.get(found.path.as_str()));
            edges.extend(to.filter(|to| **to != from).map(|to| (from.min(*to), from.max(*to))));
        }
        edges.sort_unstable();
        edges.dedup();
        let mut links = vec![0; places.len()];
        for (a, b) in &edges {
            links[*a] += 1;
            links[*b] += 1;
        }
        let known: BTreeMap<&str, [f32; 2]> = old.dots.iter().map(|dot| (dot.path.as_str(), dot.at)).collect();
        let dot = |(place, note): (usize, &std::sync::Arc<super::Note>)| {
            let (turn, far) = (place as f32 * 2.399_963, 26. * (place as f32 + 0.5).sqrt());
            let at = known.get(note.path.as_str()).copied().unwrap_or([turn.cos() * far, turn.sin() * far]);
            Dot { path: note.path.clone(), title: note.title.clone(), links: links[place], at, speed: [0.; 2] }
        };
        let dots = index.notes.values().enumerate().map(dot).collect();
        Self { dots, edges, heat: 1. }
    }

    pub fn reach(&self, index: usize) -> f32 {
        (4. + (self.dots[index].links as f32).sqrt() * 2.).min(22.)
    }

    fn apart(&mut self) {
        let cell = |at: [f32; 2]| ((at[0] / CELL).floor() as i32, (at[1] / CELL).floor() as i32);
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        self.dots.iter().enumerate().for_each(|(index, dot)| cells.entry(cell(dot.at)).or_default().push(index));
        for a in 0..self.dots.len() {
            let (x, y) = cell(self.dots[a].at);
            for spot in (-1..=1).flat_map(|right| (-1..=1).map(move |down| (x + right, y + down))) {
                for b in cells.get(&spot).into_iter().flatten().copied().filter(|b| *b > a) {
                    let least = self.reach(a) + self.reach(b) + GAP;
                    let (x, y) = (self.dots[a].at[0] - self.dots[b].at[0], self.dots[a].at[1] - self.dots[b].at[1]);
                    let far = x.hypot(y);
                    if far < least {
                        let by = (least - far) / far.max(0.5) * 0.35;
                        let (x, y) = if far < 0.01 { (1., 0.4) } else { (x, y) };
                        self.dots[a].at = [self.dots[a].at[0] + x * by, self.dots[a].at[1] + y * by];
                        self.dots[b].at = [self.dots[b].at[0] - x * by, self.dots[b].at[1] - y * by];
                    }
                }
            }
        }
    }

    pub fn step(&mut self) -> bool {
        if self.heat < COLD || self.dots.is_empty() {
            return false;
        }
        let weight = |dot: &Dot| 90. + 70. * (dot.links as f32).sqrt().min(7.);
        let crowd = Crowd::new(self.dots.iter().map(|dot| (dot.at, weight(dot))));
        let heat = self.heat;
        for dot in &mut self.dots {
            let push = crowd.push(dot.at);
            for axis in 0..2 {
                dot.speed[axis] += (push[axis] - dot.at[axis] * PULL) * heat;
            }
        }
        for (a, b) in &self.edges {
            let (from, to) = (&self.dots[*a], &self.dots[*b]);
            let by = [0, 1].map(|axis| to.at[axis] + to.speed[axis] - from.at[axis] - from.speed[axis]);
            let long = by[0].hypot(by[1]).max(1.);
            let (one, two) = (from.links as f32, to.links as f32);
            let wanted = 46. + 9. * (one.sqrt() + two.sqrt()).min(16.);
            let force = (long - wanted) / long * heat / one.min(two).max(1.);
            let share = one / (one + two);
            for (axis, by) in by.into_iter().enumerate() {
                self.dots[*b].speed[axis] -= by * force * share;
                self.dots[*a].speed[axis] += by * force * (1. - share);
            }
        }
        for dot in &mut self.dots {
            for axis in 0..2 {
                dot.speed[axis] = (dot.speed[axis] * 0.6).clamp(-120., 120.);
                dot.at[axis] += dot.speed[axis];
            }
        }
        self.apart();
        self.heat *= 0.98;
        true
    }
}
