use super::Index;
use std::collections::{BTreeMap, HashMap};

const MANY: usize = 600;
const CELL: f32 = 240.;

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

    fn pairs(&self) -> Vec<(usize, usize)> {
        let count = self.dots.len();
        if count <= MANY {
            return (0..count).flat_map(|a| (a + 1..count).map(move |b| (a, b))).collect();
        }
        let cell = |at: [f32; 2]| ((at[0] / CELL).floor() as i32, (at[1] / CELL).floor() as i32);
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        self.dots.iter().enumerate().for_each(|(index, dot)| cells.entry(cell(dot.at)).or_default().push(index));
        let mut pairs = Vec::new();
        for (a, dot) in self.dots.iter().enumerate() {
            let (x, y) = cell(dot.at);
            for spot in (-1..=1).flat_map(|right| (-1..=1).map(move |down| (x + right, y + down))) {
                pairs.extend(cells.get(&spot).into_iter().flatten().filter(|b| **b > a).map(|b| (a, *b)));
            }
        }
        pairs
    }

    pub fn step(&mut self) -> bool {
        if self.heat < 0.01 {
            return false;
        }
        let mut push = vec![[0f32; 2]; self.dots.len()];
        for (a, b) in self.pairs() {
            let (x, y) = (self.dots[a].at[0] - self.dots[b].at[0], self.dots[a].at[1] - self.dots[b].at[1]);
            let far = (x * x + y * y).max(16.);
            let force = 1800. / far / far.sqrt().max(1.);
            (push[a][0], push[a][1]) = (push[a][0] + x * force, push[a][1] + y * force);
            (push[b][0], push[b][1]) = (push[b][0] - x * force, push[b][1] - y * force);
        }
        for (a, b) in &self.edges {
            let (x, y) = (self.dots[*b].at[0] - self.dots[*a].at[0], self.dots[*b].at[1] - self.dots[*a].at[1]);
            let long = (x * x + y * y).sqrt().max(1.);
            let force = (long - 90.) * 0.06 / long;
            (push[*a][0], push[*a][1]) = (push[*a][0] + x * force, push[*a][1] + y * force);
            (push[*b][0], push[*b][1]) = (push[*b][0] - x * force, push[*b][1] - y * force);
        }
        for (dot, push) in self.dots.iter_mut().zip(push) {
            for axis in 0..2 {
                let pull = push[axis] - dot.at[axis] * 0.012;
                dot.speed[axis] = (dot.speed[axis] * 0.6 + pull * self.heat).clamp(-30., 30.);
                dot.at[axis] += dot.speed[axis];
            }
        }
        self.heat *= 0.985;
        true
    }
}
