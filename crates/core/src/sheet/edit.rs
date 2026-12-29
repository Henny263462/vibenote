use super::refs::{Axis, carried, deleted, inserted, shift};
use super::{Grid, Style, Work};
use crate::calc::{Spot, Value, column_name};
use crate::markdown::Align;
use std::cmp::Ordering;

impl Grid {
    fn formulas(&mut self, change: impl Fn(&str) -> String) {
        self.rows.iter_mut().flatten().filter(|cell| cell.starts_with('=')).for_each(|cell| *cell = change(cell));
    }

    fn styles(&mut self, change: impl Fn(Spot) -> Option<Spot>, column: impl Fn(usize) -> Option<usize>) {
        let Some(look) = &mut self.look else { return };
        let old = std::mem::take(&mut look.styles);
        look.styles = old
            .into_iter()
            .filter_map(|(name, style)| {
                let name = match Spot::read(&name) {
                    Some(spot) => change(spot)?.to_string(),
                    None => column_name(column(Spot::read(&format!("{name}1"))?.column)?),
                };
                Some((name, style))
            })
            .collect();
    }

    pub fn add_row(&mut self, at: usize) {
        let at = at.min(self.rows.len());
        for (row, cells) in self.rows.iter_mut().enumerate() {
            cells.iter_mut().for_each(|cell| *cell = inserted(cell, Axis::Row, at, row == at));
        }
        self.styles(|spot| Some(Spot { row: spot.row + (spot.row >= at) as usize, ..spot }), Some);
        self.rows.insert(at, vec![String::new(); self.aligns.len()]);
    }

    pub fn drop_row(&mut self, at: usize) {
        if at >= self.rows.len() {
            return;
        }
        self.rows.remove(at);
        self.formulas(|cell| deleted(cell, Axis::Row, at));
        self.styles(|spot| (spot.row != at).then(|| Spot { row: spot.row - (spot.row > at) as usize, ..spot }), Some);
    }

    pub fn add_column(&mut self, at: usize) {
        let at = at.min(self.aligns.len());
        self.formulas(|cell| inserted(cell, Axis::Column, at, false));
        let next = |column: usize| column + (column >= at) as usize;
        self.styles(|spot| Some(Spot { column: next(spot.column), ..spot }), |column| Some(next(column)));
        self.rows.iter_mut().for_each(|row| row.insert(at, String::new()));
        self.aligns.insert(at, Align::Left);
    }

    pub fn drop_column(&mut self, at: usize) {
        if at >= self.aligns.len() {
            return;
        }
        self.rows.iter_mut().for_each(|row| drop(row.remove(at)));
        self.aligns.remove(at);
        self.formulas(|cell| deleted(cell, Axis::Column, at));
        let next = |column: usize| (column != at).then(|| column - (column > at) as usize);
        self.styles(|spot| Some(Spot { column: next(spot.column)?, ..spot }), next);
    }

    pub fn sort(&mut self, column: usize, down: bool) {
        let work = Work::new(self);
        let last = self.rows.len() - self.has_total() as usize;
        if last < 3 {
            return;
        }
        let mut order: Vec<usize> = (1..last).collect();
        order.sort_by(|a, b| {
            let of = |row: usize| work.at(Spot { row, column }).unwrap_or(Value::Blank);
            let (a, b) = (of(*a), of(*b));
            match (a == Value::Blank, b == Value::Blank) {
                (false, false) if down => compare(&b, &a),
                (false, false) => compare(&a, &b),
                (blank, other) => blank.cmp(&other),
            }
        });
        let old = self.rows.clone();
        for (new, from) in order.iter().enumerate() {
            self.rows[new + 1] = old[*from].iter().map(|cell| carried(cell, *from, new + 1)).collect();
        }
        let place = |row: usize| order.iter().position(|from| *from == row).map_or(row, |new| new + 1);
        self.styles(|spot| Some(Spot { row: place(spot.row), ..spot }), Some);
    }

    pub fn has_total(&self) -> bool {
        let sums = |cell: &String| {
            let cell = cell.to_lowercase();
            cell.starts_with('=')
                && ["sum", "summe", "average", "mittelwert", "count", "anzahl"].iter().any(|name| cell[1..].starts_with(name))
                && cell.contains(':')
        };
        self.rows.len() > 2 && self.rows.last().is_some_and(|row| row.iter().any(sums))
    }

    pub fn total(&mut self, column: usize, name: &str) -> Spot {
        let letter = column_name(column);
        if !self.has_total() {
            let blank = self.rows.last().is_some_and(|row| self.rows.len() > 2 && row.iter().all(String::is_empty));
            if !blank {
                self.rows.push(vec![String::new(); self.aligns.len()]);
            }
        }
        let row = self.rows.len() - 1;
        self.rows[row][column] = format!("={name}({letter}2:{letter}{row})");
        Spot { row, column }
    }

    pub fn fill_down(&mut self, spot: Spot) {
        let last = self.rows.len() - self.has_total() as usize;
        let from = self.rows[spot.row][spot.column].clone();
        let number = |text: &str| text.parse::<i64>().ok();
        let step = spot.row.checked_sub(1).and_then(|above| Some(number(&from)? - number(&self.rows[above][spot.column])?));
        for (row, by) in self.rows[..last].iter_mut().skip(spot.row + 1).zip(1_isize..) {
            row[spot.column] = match (number(&from), step) {
                (Some(number), Some(step)) => (number + step * by as i64).to_string(),
                _ => shift(&from, by, 0),
            };
        }
    }

    pub fn paste(&mut self, spot: Spot, rows: &[Vec<String>]) {
        for (down, row) in rows.iter().enumerate() {
            for (right, cell) in row.iter().enumerate() {
                self.put(Spot { row: spot.row + down, column: spot.column + right }, cell);
            }
        }
    }

    pub fn set_format(&mut self, spot: Spot, whole: bool, format: &str) {
        self.set_style(spot, whole, format, |style| &mut style.format);
    }

    pub fn set_fill(&mut self, spot: Spot, whole: bool, fill: &str) {
        self.set_style(spot, whole, fill, |style| &mut style.fill);
    }

    fn set_style(&mut self, spot: Spot, whole: bool, value: &str, part: impl Fn(&mut Style) -> &mut Option<String>) {
        let column = column_name(spot.column);
        if whole {
            for row in 0..self.rows.len() {
                *part(self.style_mut(&Spot { row, ..spot }.to_string())) = None;
            }
        }
        let under = !whole && part(self.style_mut(&column)).is_some();
        let name = if whole { column } else { spot.to_string() };
        *part(self.style_mut(&name)) = (under || !value.is_empty()).then(|| value.to_string());
        self.look.iter_mut().for_each(|look| look.styles.retain(|_, style| *style != Style::default()));
    }

    pub fn advance(&mut self) {
        self.look.get_or_insert_default();
    }
}

fn compare(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.total_cmp(b),
        (Value::Number(_), _) => Ordering::Less,
        (_, Value::Number(_)) => Ordering::Greater,
        _ => {
            let (a, b) = (a.text(), b.text());
            let day = |text: &str| crate::search::day_of(text);
            match (day(&a), day(&b)) {
                (Some(a), Some(b)) => a.cmp(&b),
                _ => crate::names::natural(&a, &b),
            }
        }
    }
}
