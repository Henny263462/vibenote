use super::{Kind, Plan};
use crate::calc::{Spot, Value, comma, show};
use crate::sheet::{Grid, Table, Work, format};
use vibenote_lang::t;

pub const MOST: usize = 8;
const ROWS: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Series {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub code: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub labels: Vec<String>,
    pub places: Vec<f64>,
    pub series: Vec<Series>,
}

pub fn tables(text: &str) -> Vec<Table> {
    Table::all(text)
}

fn name_of(table: &Table) -> &str {
    table.grid.look.as_ref().and_then(|look| look.name.as_deref()).unwrap_or_default()
}

fn own(text: &str) -> Grid {
    let first = text.lines().next().unwrap_or_default();
    let mark = ['\t', ';', '|', ','].into_iter().max_by_key(|mark| first.matches(*mark).count()).unwrap_or(';');
    let rows: Vec<Vec<String>> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.trim().trim_matches('|').split(mark).map(|cell| cell.trim().trim_matches('"').to_string()).collect())
        .collect();
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
    let even = |mut row: Vec<String>| {
        row.resize(wide, String::new());
        row
    };
    Grid { rows: rows.into_iter().map(even).collect(), aligns: vec![Default::default(); wide], look: None }
}

impl Data {
    pub fn grid(plan: &Plan, text: &str, at: usize) -> Option<Grid> {
        if !plan.data.is_empty() {
            return Some(own(&plan.data)).filter(|grid| grid.rows.len() > 1);
        }
        let mut tables = tables(text);
        let wanted = plan.table.to_lowercase();
        let named = tables.iter().position(|table| !wanted.is_empty() && name_of(table).to_lowercase() == wanted);
        if named.is_none() && !wanted.is_empty() {
            return None;
        }
        let near = tables.iter().rposition(|table| table.range.end <= at).or(if tables.is_empty() { None } else { Some(0) });
        Some(tables.swap_remove(named.or(near)?).grid)
    }

    pub fn heads(grid: &Grid) -> Vec<String> {
        let work = Work::new(grid);
        (0..grid.columns()).map(|column| label(grid, &work, Spot { row: 0, column })).collect()
    }

    pub fn new(plan: &Plan, grid: &Grid) -> Self {
        let work = Work::new(grid);
        let heads: Vec<String> = (0..grid.columns()).map(|column| label(grid, &work, Spot { row: 0, column })).collect();
        let find = |name: &str| heads.iter().position(|head| head.to_lowercase() == name.to_lowercase());
        let last = (grid.rows.len() - grid.has_total() as usize).min(ROWS);
        let filled = |row: &usize| (0..grid.columns()).any(|column| !matches!(work.at(Spot { row: *row, column }), Ok(Value::Blank)));
        let rows: Vec<usize> = (1..last).filter(filled).collect();
        let number = |row: usize, column: usize| match work.at(Spot { row, column }) {
            Ok(Value::Number(number)) if number.is_finite() => Some(number),
            _ => None,
        };
        let counts = |column: usize| rows.iter().filter(|row| number(**row, column).is_some()).count();
        let numeric = |column: usize| !rows.is_empty() && counts(column) * 2 >= rows.len();
        let x = find(&plan.x).filter(|_| !plan.x.is_empty());
        let free = plan.x.is_empty() && plan.kind != Kind::Scatter && (0..grid.columns()).all(numeric) && grid.columns() < 2;
        let x = if free { None } else { x.or((grid.columns() > 0).then_some(0)) };
        let chosen: Vec<usize> = plan.y.iter().filter_map(|name| find(name)).collect();
        let auto = || (0..grid.columns()).filter(|column| Some(*column) != x && numeric(*column)).collect();
        let columns: Vec<usize> = if chosen.is_empty() { auto() } else { chosen };
        let series = columns.iter().map(|column| Series {
            name: heads[*column].clone(),
            values: rows.iter().map(|row| number(*row, *column)).collect(),
            code: rows.first().and_then(|row| grid.style(Spot { row: *row, column: *column }).format),
        });
        let mut data = Self {
            labels: rows.iter().map(|row| x.map_or_else(|| row.to_string(), |column| label(grid, &work, Spot { row: *row, column }))).collect(),
            places: rows.iter().enumerate().map(|(index, row)| x.and_then(|column| number(*row, column)).unwrap_or(index as f64 + 1.)).collect(),
            series: series.collect(),
        };
        if plan.kind.is_round() {
            data.series.truncate(1);
            data.fold_rows();
        } else {
            data.fold_series(if plan.kind == Kind::Scatter { 3 } else { MOST });
        }
        data
    }

    fn fold_series(&mut self, most: usize) {
        if self.series.len() <= most {
            return;
        }
        let rest = self.series.split_off(most - 1);
        let sum = |row: usize| rest.iter().filter_map(|one| one.values[row]).reduce(|sum, one| sum + one);
        let values = (0..self.labels.len()).map(sum).collect();
        self.series.push(Series { name: t("Other").into(), values, code: rest[0].code.clone() });
    }

    fn fold_rows(&mut self) {
        let Some(series) = self.series.first_mut() else { return };
        let keep: Vec<usize> = (0..series.values.len()).filter(|row| series.values[*row].is_some_and(|value| value > 0.)).collect();
        let mut order = keep.clone();
        order.sort_by(|a, b| series.values[*b].partial_cmp(&series.values[*a]).unwrap_or(std::cmp::Ordering::Equal));
        let many = order.len() > MOST;
        let big = &order[..if many { MOST - 1 } else { order.len() }];
        let rest: f64 = order[big.len()..].iter().filter_map(|row| series.values[*row]).sum();
        let kept: Vec<usize> = keep.into_iter().filter(|row| big.contains(row)).collect();
        self.labels = kept.iter().map(|row| self.labels[*row].clone()).collect();
        series.values = kept.iter().map(|row| series.values[*row]).collect();
        if many {
            self.labels.push(t("Other").into());
            series.values.push(Some(rest));
        }
        self.places = (0..self.labels.len()).map(|row| row as f64).collect();
    }

    pub fn is_empty(&self) -> bool {
        self.series.iter().all(|series| series.values.iter().all(Option::is_none))
    }

    pub fn say(&self, series: usize, value: f64) -> String {
        match self.series.get(series).and_then(|series| series.code.as_deref()) {
            Some(code) => format(Some(code), &Value::Number(value), comma()),
            None => grouped(value),
        }
    }

    pub fn tick(&self, value: f64, places: usize) -> String {
        let code =
            self.series.first().and_then(|series| series.code.clone()).filter(|code| self.series.iter().all(|one| one.code.as_ref() == Some(code)));
        let size = value.abs();
        let percent = code.as_deref().is_some_and(|code| code.contains('%'));
        let base = code.unwrap_or_else(|| "#,##0".into());
        let (value, places, mark) = match size {
            _ if percent => (value, places.saturating_sub(2), ""),
            _ if size >= 1e9 => (value / 1e9, 1, " Mrd."),
            _ if size >= 1e6 => (value / 1e6, 1, " Mio."),
            _ => (value, places, ""),
        };
        let places = if mark.is_empty() || (value * 10.).round() % 10. != 0. { places } else { 0 };
        let text = format(Some(&crate::sheet::with_places(&base, places)), &Value::Number(value), comma());
        match (mark, comma()) {
            ("", _) => text,
            (mark, true) => join(&text, mark),
            (mark, _) => join(&text, if mark == " Mrd." { "B" } else { "M" }),
        }
    }
}

fn join(text: &str, mark: &str) -> String {
    let end = text.rfind(|letter: char| letter.is_ascii_digit()).map_or(text.len(), |at| at + 1);
    format!("{}{mark}{}", &text[..end], &text[end..])
}

fn grouped(value: f64) -> String {
    let text = show(value, false);
    let places = text.split_once('.').map_or(0, |(_, rest)| rest.len()).min(4);
    if text.contains('e') { show(value, comma()) } else { format(Some(&crate::sheet::with_places("#,##0", places)), &Value::Number(value), comma()) }
}

fn label(grid: &Grid, work: &Work, spot: Spot) -> String {
    match grid.shown(work, spot, comma()) {
        Some(Ok(text)) => text,
        Some(Err(fault)) => fault.to_string(),
        None => crate::markdown::plain(&grid.rows[spot.row][spot.column]).trim().to_string(),
    }
}
