use super::suggest::{Act as Way, Hint, Suggest};
use super::{Board, Drag, Place, Said};
use crate::sheet::Act;
use gpui::{Context, MouseDownEvent, Pixels, Point};
use std::ops::Range;
use vibenote_core::calc::{NAMES, Spot, column_name, comma};
use vibenote_core::markdown::Align;
use vibenote_core::sheet::{Grid, Table};
use vibenote_core::text::Buffer;

fn own_name(entry: &(&str, &str, u8, u8)) -> (String, String) {
    let other = entry.1.split(' ').next().unwrap_or_default();
    let pair = if comma() && !other.is_empty() { (other, entry.0) } else { (entry.0, other) };
    (pair.0.to_uppercase(), pair.1.to_uppercase())
}

pub fn functions(buffer: &Buffer) -> Option<Suggest> {
    let table = Table::at(&buffer.text, buffer.head).filter(|table| table.grid.look.is_some())?;
    let spot = table.spot(buffer.head)?;
    let start = table.cells.get(spot.row)?.get(spot.column)?.start;
    let before = buffer.text.get(start..buffer.head)?.strip_prefix('=')?;
    let from = before.char_indices().rev().take_while(|(_, letter)| letter.is_alphabetic()).last()?.0;
    let word = before[from..].to_lowercase();
    if word.chars().count() < 2 || before.matches('"').count() % 2 == 1 {
        return None;
    }
    let starts = |entry: &&(&str, &str, u8, u8)| entry.0.starts_with(&word) || entry.1.split(' ').any(|other| other.starts_with(&word));
    let list = NAMES.iter().filter(starts).take(8).map(|entry| {
        let (title, note) = own_name(entry);
        Hint { icon: "calc", act: Way::Put(format!("{title}{}", if entry.3 == 0 { "()" } else { "(" })), title, note }
    });
    Some(Suggest { from: start + 1 + from, list: list.collect(), at: 0 })
}

impl Board {
    pub fn on_table(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Grid, Spot) -> Spot) {
        self.alter(false, cx, |buffer| buffer.table(change));
    }

    pub fn here(&self) -> Option<(Table, Spot)> {
        let buffer = &self.edit.as_ref().filter(|edit| edit.place != Place::Title)?.buffer;
        let table = Table::at(&buffer.text, buffer.head)?;
        let spot = table.spot(buffer.head)?;
        Some((table, spot))
    }

    pub(super) fn run_table(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(what) = id.strip_prefix("table.") else { return false };
        let what = what.to_string();
        self.on_table(cx, |grid, spot| {
            let Spot { row, column } = spot;
            match what.as_str() {
                "row.above" => grid.add_row(row.max(1)),
                "row.below" => {
                    grid.add_row(row + 1);
                    return Spot { row: row + 1, column };
                }
                "row.delete" if grid.rows.len() > 1 => grid.drop_row(row),
                "column.left" => grid.add_column(column),
                "column.right" => {
                    grid.add_column(column + 1);
                    return Spot { row, column: column + 1 };
                }
                "column.delete" => grid.drop_column(column),
                "align.left" => grid.aligns[column] = Align::Left,
                "align.center" => grid.aligns[column] = Align::Center,
                "align.right" => grid.aligns[column] = Align::Right,
                "sort.up" | "sort.down" => grid.sort(column, what == "sort.down"),
                "total" => {
                    grid.advance();
                    return grid.total(column, if comma() { "SUMME" } else { "SUM" });
                }
                "fill" => grid.fill_down(spot),
                "advance" => grid.advance(),
                "simple" => *grid = grid.flat(comma()),
                "delete" => grid.rows.clear(),
                _ => {}
            }
            spot
        });
        true
    }

    pub(super) fn act_table(&mut self, id: &str, act: Act, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let place = Place::Item(id.into());
        match act {
            Act::Widen(at, column, wide) => {
                let near = self.edit.as_ref().is_some_and(|edit| edit.place == place) && self.here().is_some_and(|here| here.0.range.start == at);
                if !near {
                    self.start(place, at, cx);
                }
                self.drag = Some(Drag::Column { column, from: self.spot(event.position), wide });
            }
            Act::Column(at) if self.refer(&place, at, true, cx) => {}
            Act::Column(at) | Act::Row(at) => {
                self.start(place, at, cx);
                cx.emit(Said::Menu(event.position));
            }
            Act::Grow(_, row) => self.on_table(cx, |grid, spot| {
                if row {
                    grid.add_row(grid.rows.len());
                    return Spot { row: grid.rows.len() - 1, column: 0 };
                }
                grid.add_column(grid.columns());
                Spot { column: grid.columns() - 1, ..spot }
            }),
            _ => {}
        }
    }

    pub(super) fn widen_column(&mut self, column: usize, wide: f32, cx: &mut Context<Self>) {
        self.alter(true, cx, |buffer| {
            buffer.table(|grid, spot| {
                grid.style_mut(&column_name(column)).width = Some(wide);
                spot
            })
        });
    }

    pub(super) fn refer(&mut self, place: &Place, at: usize, whole: bool, cx: &mut Context<Self>) -> bool {
        let Some(edit) = self.edit.as_ref().filter(|edit| edit.place == *place && edit.buffer.is_empty()) else { return false };
        let head = edit.buffer.head;
        let waits = edit.buffer.text[..head].trim_end().ends_with(['=', '(', '+', '-', '*', '/', '^', ';', ',', ':', '<', '>', '&']);
        let Some((table, own)) =
            self.here().filter(|(table, own)| waits && table.grid.look.is_some() && table.grid.is_formula(*own) || waits && opens(table, *own))
        else {
            return false;
        };
        let Some(spot) = table.spot(at).filter(|spot| table.range.contains(&at) && *spot != own) else { return false };
        let name = if whole {
            let last = table.grid.rows.len() - (own.row + 1 == table.grid.rows.len()) as usize;
            let letter = column_name(spot.column);
            format!("{letter}2:{letter}{}", last.max(2))
        } else {
            spot.to_string()
        };
        self.alter(true, cx, |buffer| buffer.insert(&name));
        self.drag = (!whole).then_some(Drag::Refer { put: head..head + name.len(), from: spot });
        true
    }

    pub(super) fn refer_to(&mut self, put: Range<usize>, from: Spot, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(place) = self.edit.as_ref().map(|edit| edit.place.clone()) else { return };
        let index = self.index_at(&place, at);
        let Some((table, own)) = self.here() else { return };
        let Some(to) = table.spot(index).filter(|to| table.range.contains(&index) && *to != own) else { return };
        let (first, last) = from.around(to);
        let name = if first == last { first.to_string() } else { format!("{first}:{last}") };
        if table_text(self, &put) != Some(&name) {
            self.alter(true, cx, |buffer| buffer.replace(put.clone(), &name));
            self.drag = Some(Drag::Refer { put: put.start..put.start + name.len(), from });
        }
    }

    pub fn paste_cells(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let text = text.replace("\r\n", "\n");
        let text = text.trim_end_matches('\n');
        let lines: Vec<&str> = text.split('\n').collect();
        let tabs = lines[0].matches('\t').count();
        let inside = self.here().is_some();
        let even = lines.iter().all(|line| line.matches('\t').count() == tabs);
        let table = tabs > 0 && even && lines.len() > 1 && lines.iter().any(|line| !line.starts_with('\t'));
        if self.edit.is_none() || !(table || inside && (tabs > 0 || lines.len() > 1)) || self.in_code() {
            return false;
        }
        let rows = vibenote_dig::split_by(text, '\t');
        if inside {
            self.on_table(cx, |grid, spot| {
                grid.paste(spot, &rows);
                spot
            });
        } else {
            let mut grid = Grid::default();
            grid.paste(Spot { row: 0, column: 0 }, &rows);
            grid.advance();
            self.alter(false, cx, |buffer| buffer.put_block(&grid.write(), 2));
        }
        true
    }

    fn in_code(&self) -> bool {
        use vibenote_core::markdown::{Block, lines};
        let Some(edit) = &self.edit else { return false };
        let line = lines(&edit.buffer.text).into_iter().find(|line| edit.buffer.head <= line.range.end);
        line.is_some_and(|line| matches!(line.block, Block::Code | Block::Math | Block::Front))
    }
}

fn opens(table: &Table, own: Spot) -> bool {
    table.grid.look.is_some() && table.grid.rows[own.row][own.column] == "="
}

fn table_text<'a>(board: &'a Board, put: &Range<usize>) -> Option<&'a str> {
    board.edit.as_ref()?.buffer.text.get(put.clone())
}
