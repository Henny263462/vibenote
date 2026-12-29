use super::{Atom, Face, Row};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub path: Vec<(usize, usize)>,
    pub at: usize,
}

pub fn row_at<'a>(root: &'a Row, path: &[(usize, usize)]) -> &'a Row {
    path.iter().fold(root, |row, (atom, child)| &row[*atom].rows[*child])
}

pub fn row_mut<'a>(root: &'a mut Row, path: &[(usize, usize)]) -> &'a mut Row {
    path.iter().fold(root, |row, (atom, child)| &mut row[*atom].rows[*child])
}

pub fn places(root: &Row) -> Vec<Place> {
    let mut out = Vec::new();
    gather(root, &mut Vec::new(), &mut out);
    out
}

fn gather(row: &Row, path: &mut Vec<(usize, usize)>, out: &mut Vec<Place>) {
    out.push(Place { path: path.clone(), at: 0 });
    for (index, atom) in row.iter().enumerate() {
        for (child, row) in atom.rows.iter().enumerate() {
            path.push((index, child));
            gather(row, path, out);
            path.pop();
        }
        out.push(Place { path: path.clone(), at: index + 1 });
    }
}

pub fn beside(atom: &Atom, child: usize, down: bool) -> Option<usize> {
    let next = |from: usize, to: usize| (child == from).then_some(to);
    match &atom.face {
        Face::Fraction if down => next(0, 1),
        Face::Fraction => next(1, 0),
        Face::Both | Face::Big(_) if down => next(1, 0),
        Face::Both | Face::Big(_) => next(0, 1),
        Face::Table(_, wide) if down => Some(child + wide).filter(|child| *child < atom.rows.len()),
        Face::Table(_, wide) => child.checked_sub(*wide),
        _ => None,
    }
}
