use super::walk::{beside, places, row_at, row_mut};
use super::write::Look;
use super::{Atom, Face, Place, Row, read, write};
use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Editor {
    pub root: Row,
    pub place: Place,
    pub anchor: Option<usize>,
}

impl Editor {
    pub fn new(latex: &str) -> Self {
        let root = read(latex);
        let at = root.len();
        Self { root, place: Place { path: Vec::new(), at }, anchor: None }
    }

    pub fn latex(&self) -> String {
        write(&self.root)
    }

    pub fn shown(&self, marks: &[&Place], hole: &dyn Fn(bool) -> String) -> String {
        let mut out = String::new();
        Look { marks, hole }.row(&self.root, &mut Place::default(), &mut out);
        out
    }

    pub fn places(&self) -> Vec<Place> {
        places(&self.root)
    }

    pub(super) fn row(&self) -> &Row {
        row_at(&self.root, &self.place.path)
    }

    pub(super) fn row_mut(&mut self) -> &mut Row {
        row_mut(&mut self.root, &self.place.path)
    }

    pub(super) fn parent(&self) -> Option<(&Atom, usize)> {
        let ((atom, child), front) = self.place.path.split_last()?;
        Some((&row_at(&self.root, front)[*atom], *child))
    }

    pub fn chosen(&self) -> Option<Range<usize>> {
        let anchor = self.anchor.filter(|anchor| *anchor != self.place.at)?;
        Some(anchor.min(self.place.at)..anchor.max(self.place.at))
    }

    pub fn go(&mut self, place: Place) {
        (self.place, self.anchor) = (place, None);
    }

    pub fn step(&mut self, ahead: bool, keep: bool) -> bool {
        if keep {
            let anchor = self.anchor.unwrap_or(self.place.at);
            let long = self.row().len();
            self.place.at = if ahead { (self.place.at + 1).min(long) } else { self.place.at.saturating_sub(1) };
            self.anchor = Some(anchor);
            return true;
        }
        if let Some(range) = self.chosen() {
            self.place.at = if ahead { range.end } else { range.start };
            self.anchor = None;
            return true;
        }
        self.anchor = None;
        let all = self.places();
        let here = all.iter().position(|place| *place == self.place).unwrap_or(0);
        let next = if ahead { all.get(here + 1) } else { here.checked_sub(1).and_then(|index| all.get(index)) };
        next.cloned().map(|next| self.place = next).is_some()
    }

    pub fn rise(&mut self, down: bool) -> bool {
        self.anchor = None;
        for depth in (0..self.place.path.len()).rev() {
            let (atom, child) = self.place.path[depth];
            let Some(next) = beside(&row_at(&self.root, &self.place.path[..depth])[atom], child, down) else { continue };
            self.place.path.truncate(depth);
            self.place.path.push((atom, next));
            self.place.at = self.place.at.min(self.row().len());
            return true;
        }
        false
    }

    pub fn edge(&mut self, end: bool) {
        self.anchor = None;
        self.place.at = if end { self.row().len() } else { 0 };
    }

    pub fn all(&mut self) {
        self.place = Place { path: Vec::new(), at: self.root.len() };
        self.anchor = Some(0);
    }

    pub fn leave(&mut self) -> bool {
        self.anchor = None;
        let Some((atom, _)) = self.place.path.pop() else { return false };
        self.place.at = atom + 1;
        true
    }

    pub fn tab(&mut self, back: bool) -> bool {
        let all = self.places();
        let here = all.iter().position(|place| *place == self.place).unwrap_or(0);
        let empty = |place: &&Place| row_at(&self.root, &place.path).is_empty() && !place.path.is_empty();
        let found = if back { all[..here].iter().rev().find(empty) } else { all[here + 1..].iter().find(empty) };
        let next = found.cloned();
        match next {
            Some(next) => self.go(next),
            None if back => return false,
            None => return self.leave(),
        }
        true
    }

    pub(super) fn cut(&mut self) -> Row {
        let Some(range) = self.chosen() else { return Row::new() };
        self.place.at = range.start;
        self.anchor = None;
        self.row_mut().drain(range).collect()
    }

    pub fn taken(&mut self, cut: bool) -> String {
        let Some(range) = self.chosen() else { return String::new() };
        let text = write(&self.row()[range].to_vec());
        if cut {
            self.cut();
        }
        text
    }

    pub fn put(&mut self, latex: &str) {
        let kept = self.cut();
        self.insert(read(latex), kept);
    }

    pub(super) fn insert(&mut self, mut new: Row, kept: Row) {
        let at = self.place.at;
        let count = new.len();
        let mut inner = places(&new).into_iter().filter(|place| !place.path.is_empty() && row_at(&new, &place.path).is_empty());
        let hole = inner.next();
        let further = inner.next();
        drop(inner);
        let filled = !kept.is_empty();
        if let Some(hole) = hole.as_ref().filter(|_| filled) {
            *row_mut(&mut new, &hole.path) = kept;
        } else {
            new.splice(0..0, kept);
        }
        self.row_mut().splice(at..at, new);
        let next = if filled { further } else { hole };
        match next {
            Some(mut hole) => {
                hole.path[0].0 += at;
                self.place.path.extend(hole.path);
                self.place.at = 0;
            }
            None => self.place.at = at + count.max(1),
        }
        self.place.at = self.place.at.min(self.row().len());
    }

    pub fn erase(&mut self, ahead: bool) -> bool {
        if self.chosen().is_some() {
            self.cut();
            return true;
        }
        self.anchor = None;
        let (at, long) = (self.place.at, self.row().len());
        let index = if ahead { Some(at).filter(|at| *at < long) } else { at.checked_sub(1) };
        let Some(index) = index else { return !ahead && self.unwrap() };
        let atom = &self.row()[index];
        if atom.rows.iter().all(Vec::is_empty) {
            self.row_mut().remove(index);
            self.place.at = index;
        } else {
            let child = if ahead { 0 } else { atom.rows.len() - 1 };
            let end = if ahead { 0 } else { atom.rows[child].len() };
            self.place.path.push((index, child));
            self.place.at = end;
        }
        true
    }

    fn unwrap(&mut self) -> bool {
        let Some((atom, child)) = self.place.path.last().copied() else { return false };
        if child > 0 {
            self.place.path.pop();
            self.place.path.push((atom, child - 1));
            self.place.at = self.row().len();
            return true;
        }
        self.place.path.pop();
        let old = self.row_mut().remove(atom);
        let inner: Row = if matches!(old.face, Face::Table(..)) { Row::new() } else { old.rows.into_iter().flatten().collect() };
        self.row_mut().splice(atom..atom, inner);
        self.place.at = atom;
        true
    }

    pub fn in_table(&self) -> bool {
        self.table().is_some()
    }

    fn table(&self) -> Option<usize> {
        (0..self.place.path.len()).rev().find(|depth| {
            let atom = &row_at(&self.root, &self.place.path[..*depth])[self.place.path[*depth].0];
            matches!(atom.face, Face::Table(..))
        })
    }

    pub fn grow(&mut self, column: bool) {
        let Some(depth) = self.table() else { return };
        let (index, child) = self.place.path[depth];
        let atom = &mut row_mut(&mut self.root, &self.place.path[..depth])[index];
        let Face::Table(_, wide) = &mut atom.face else { return };
        let (row, side) = (child / *wide, child % *wide);
        let next = if column {
            (0..atom.rows.len() / *wide).rev().for_each(|row| atom.rows.insert(row * *wide + side + 1, Row::new()));
            *wide += 1;
            row * *wide + side + 1
        } else {
            let start = (row + 1) * *wide;
            atom.rows.splice(start..start, vec![Row::new(); *wide]);
            start
        };
        self.place.path.truncate(depth);
        self.place.path.push((index, next));
        (self.place.at, self.anchor) = (0, None);
    }
}
