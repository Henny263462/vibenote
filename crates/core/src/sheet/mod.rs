mod edit;
mod flat;
mod format;
mod refs;
#[cfg(test)]
mod tests;
mod work;

pub use flat::flat;
pub use format::{format, places, with_places};
pub use refs::{areas, shift};
pub use work::Work;

use crate::calc::Spot;
use crate::markdown::{Align, Block, Line, TABLE_LOOK, aligns, cells, lines, tidy};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::ops::Range;

const BACK: &str = "-->";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub styles: BTreeMap<String, Style>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    pub rows: Vec<Vec<String>>,
    pub aligns: Vec<Align>,
    pub look: Option<Look>,
}

#[derive(Clone, Debug)]
pub struct Table {
    pub range: Range<usize>,
    pub grid: Grid,
    pub cells: Vec<Vec<Range<usize>>>,
}

pub fn read_look(line: &str) -> Option<Look> {
    let inner = line.trim().strip_prefix(TABLE_LOOK)?.strip_suffix(BACK)?.trim();
    if inner.is_empty() { Some(Look::default()) } else { serde_json::from_str(inner).ok() }
}

fn write_look(look: &Look) -> String {
    let inner = serde_json::to_string(look).unwrap_or_default().replace("--", "-\\u002d").replace('|', "\\u007c");
    format!("{TABLE_LOOK} {inner} {BACK}")
}

impl Table {
    pub fn read(text: &str, rows: &[Line]) -> Option<Self> {
        let (first, last) = (rows.first()?, rows.last()?);
        let look = (last.block == Block::TableLook).then(|| read_look(&text[last.range.clone()]).unwrap_or_default());
        let kinds = rows.iter().find(|row| row.block == Block::TableRule).map(|row| aligns(&text[row.range.clone()]));
        let mut aligns = kinds.unwrap_or_default();
        let body = rows.iter().filter(|row| !matches!(row.block, Block::TableRule | Block::TableLook));
        let part = |row: &Line| {
            let start = row.range.start;
            cells(&text[row.range.clone()]).into_iter().map(|cell| start + cell.start..start + cell.end).collect::<Vec<_>>()
        };
        let cells: Vec<Vec<Range<usize>>> = body.map(part).collect();
        let columns = cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let fill = |row: &Vec<Range<usize>>| {
            let mut row: Vec<String> = row.iter().map(|cell| text[cell.clone()].to_string()).collect();
            row.resize(columns, String::new());
            row
        };
        aligns.resize(columns, Align::Left);
        Some(Self { range: first.range.start..last.range.end, grid: Grid { rows: cells.iter().map(fill).collect(), aligns, look }, cells })
    }

    pub fn all(text: &str) -> Vec<Self> {
        let lines = lines(text);
        let mut out = Vec::new();
        let mut at = 0;
        while at < lines.len() {
            if lines[at].block != Block::TableHead {
                at += 1;
                continue;
            }
            let end = at + lines[at..].iter().take_while(|line| line.group == lines[at].group).count();
            out.extend(Self::read(text, &lines[at..end]));
            at = end;
        }
        out
    }

    pub fn at(text: &str, at: usize) -> Option<Self> {
        Self::all(text).into_iter().find(|table| table.range.start <= at && at <= table.range.end)
    }

    pub fn spot(&self, at: usize) -> Option<Spot> {
        let inside = |cell: &Range<usize>| cell.start <= at && at <= cell.end;
        let found = self.cells.iter().enumerate().find_map(|(row, cells)| Some(Spot { row, column: cells.iter().position(inside)? }));
        found.or_else(|| {
            let row =
                self.cells.iter().position(|cells| cells.first().is_some_and(|cell| cell.start > at)).unwrap_or(self.cells.len()).saturating_sub(1);
            Some(Spot { row, column: self.cells.get(row)?.iter().rposition(|cell| cell.start <= at).unwrap_or(0) })
        })
    }
}

impl Grid {
    pub fn shown(&self, work: &Work, spot: Spot, comma: bool) -> Option<Result<String, crate::calc::Fault>> {
        let code = self.style(spot).format;
        let value = match work.at(spot) {
            Ok(value) => value,
            Err(fault) => return Some(Err(fault)),
        };
        let number = code.is_some() && matches!(value, crate::calc::Value::Number(_));
        (self.is_formula(spot) || number).then(|| Ok(format(code.as_deref(), &value, comma)))
    }

    pub fn wide(&self, column: usize) -> Option<f32> {
        self.look.as_ref()?.styles.get(&crate::calc::column_name(column))?.width
    }

    pub fn columns(&self) -> usize {
        self.aligns.len()
    }

    pub fn write(&self) -> String {
        if self.rows.is_empty() || self.aligns.is_empty() {
            return String::new();
        }
        let table = tidy(&self.rows, &self.aligns);
        match &self.look {
            Some(look) => format!("{table}\n{}", write_look(look)),
            None => table,
        }
    }

    pub fn style(&self, spot: Spot) -> Style {
        let Some(look) = &self.look else { return Style::default() };
        let of = |name: String| look.styles.get(&name).cloned().unwrap_or_default();
        let (cell, column) = (of(spot.to_string()), of(crate::calc::column_name(spot.column)));
        Style {
            format: cell.format.or(column.format).filter(|format| !format.is_empty()),
            fill: cell.fill.or(column.fill).filter(|fill| !fill.is_empty()),
            ..column
        }
    }

    pub fn style_mut(&mut self, name: &str) -> &mut Style {
        self.look.get_or_insert_default().styles.entry(name.into()).or_default()
    }

    pub fn is_formula(&self, spot: Spot) -> bool {
        self.rows.get(spot.row).and_then(|row| row.get(spot.column)).is_some_and(|cell| cell.starts_with('=') && cell.len() > 1)
    }

    pub fn put(&mut self, spot: Spot, text: &str) {
        while self.columns() <= spot.column {
            self.aligns.push(Align::Left);
            self.rows.iter_mut().for_each(|row| row.push(String::new()));
        }
        while self.rows.len() <= spot.row {
            self.rows.push(vec![String::new(); self.aligns.len()]);
        }
        self.rows[spot.row][spot.column] = text.trim().replace(['\n', '\r'], " ").replace('|', "\\|");
    }
}
