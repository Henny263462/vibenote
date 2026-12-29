use super::{Grid, Table, Work};
use crate::calc::Spot;

impl Grid {
    pub fn flat(&self, comma: bool) -> Self {
        let work = Work::new(self);
        let one = |row: usize, column: usize, cell: &String| match self.shown(&work, Spot { row, column }, comma) {
            Some(Ok(text)) => text.replace('|', "\\|"),
            Some(Err(fault)) => fault.to_string(),
            None => cell.clone(),
        };
        let line = |(row, cells): (usize, &Vec<String>)| cells.iter().enumerate().map(|(column, cell)| one(row, column, cell)).collect();
        Self { rows: self.rows.iter().enumerate().map(line).collect(), aligns: self.aligns.clone(), look: None }
    }
}

pub fn flat(text: &str) -> String {
    let mut out = text.to_string();
    let comma = crate::calc::comma();
    for table in Table::all(text).into_iter().rev().filter(|table| table.grid.look.is_some()) {
        out.replace_range(table.range, &table.grid.flat(comma).write());
    }
    out
}
