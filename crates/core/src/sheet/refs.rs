use crate::calc::{Spot, column_name};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ref {
    spot: Spot,
    fixed: [bool; 2],
}

impl Ref {
    fn read(text: &str) -> Option<Self> {
        let rest = text.trim_start_matches('$');
        let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        let fixed = [rest[letters..].starts_with('$'), text.starts_with('$')];
        Some(Self { spot: Spot::read(text)?, fixed })
    }

    fn write(&self) -> String {
        let mark = |on: bool| if on { "$" } else { "" };
        format!("{}{}{}{}", mark(self.fixed[1]), column_name(self.spot.column), mark(self.fixed[0]), self.spot.row + 1)
    }
}

pub fn areas(formula: &str) -> Vec<(Range<usize>, Spot, Spot)> {
    let mut out: Vec<(Range<usize>, Spot, Spot)> = Vec::new();
    for (range, Ref { spot, .. }) in refs(formula) {
        match out.last_mut() {
            Some((last, from, to)) if from == to && formula[last.end..range.start].trim() == ":" => {
                last.end = range.end;
                (*from, *to) = from.around(spot);
            }
            _ => out.push((range, spot, spot)),
        }
    }
    out
}

impl Spot {
    pub fn around(self, other: Self) -> (Self, Self) {
        let from = Self { row: self.row.min(other.row), column: self.column.min(other.column) };
        (from, Self { row: self.row.max(other.row), column: self.column.max(other.column) })
    }
}

fn refs(formula: &str) -> Vec<(Range<usize>, Ref)> {
    let mut out = Vec::new();
    let (mut quoted, mut start) = (false, None);
    for (at, letter) in formula.char_indices().chain([(formula.len(), ' ')]) {
        let part = !quoted && (letter.is_alphanumeric() || matches!(letter, '$' | '_' | '.'));
        match (part, start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                start = None;
                if letter != '('
                    && let Some(found) = Ref::read(&formula[from..at])
                {
                    out.push((from..at, found));
                }
            }
            _ => {}
        }
        if letter == '"' {
            quoted = !quoted;
        }
    }
    out
}

fn rewrite(formula: &str, change: impl Fn(Ref, bool, bool) -> Option<Ref>) -> String {
    if !formula.starts_with('=') {
        return formula.into();
    }
    let found = refs(formula);
    let mut out = formula.to_string();
    for (index, (range, old)) in found.iter().enumerate().rev() {
        let first = found.get(index + 1).is_some_and(|next| formula[range.end..next.0.start].trim() == ":");
        let last = index > 0 && formula[found[index - 1].0.end..range.start].trim() == ":";
        let new = change(*old, first, last).map_or_else(|| "#REF!".to_string(), |new| new.write());
        out.replace_range(range.clone(), &new);
    }
    out
}

fn part(spot: &mut Spot, axis: Axis) -> &mut usize {
    if axis == Axis::Row { &mut spot.row } else { &mut spot.column }
}

pub fn inserted(formula: &str, axis: Axis, at: usize, below: bool) -> String {
    rewrite(formula, |mut one, first, last| {
        let place = part(&mut one.spot, axis);
        let grows = last && below && *place + 1 == at;
        let stays = first && axis == Axis::Row && at == 1;
        *place += (*place >= at && !stays || grows) as usize;
        Some(one)
    })
}

pub fn deleted(formula: &str, axis: Axis, at: usize) -> String {
    rewrite(formula, |mut one, first, last| {
        let place = part(&mut one.spot, axis);
        if *place == at && !first && !last {
            return None;
        }
        if *place > at || *place == at && last {
            *place = place.checked_sub(1)?;
        }
        Some(one)
    })
}

pub fn shift(formula: &str, rows: isize, columns: isize) -> String {
    rewrite(formula, |mut one, _, _| {
        if !one.fixed[0] {
            one.spot.row = one.spot.row.checked_add_signed(rows)?;
        }
        if !one.fixed[1] {
            one.spot.column = one.spot.column.checked_add_signed(columns)?;
        }
        Some(one)
    })
}

pub fn carried(formula: &str, from: usize, to: usize) -> String {
    rewrite(formula, |mut one, _, _| {
        if one.spot.row == from {
            one.spot.row = to;
        }
        Some(one)
    })
}
