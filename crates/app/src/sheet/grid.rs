use super::lay::Lay;
use super::shape::{Cast, Mode};
use super::table::squeeze;
use super::{Act, Chunk, Deco, Shaped};
use gpui::{Bounds, Hsla, Pixels, Rgba, TextRun, point, px, rgb, size};
use std::ops::Range;
use std::rc::Rc;
use vibenote_core::calc::{Spot, Value, column_name, comma};
use vibenote_core::markdown::Align;
use vibenote_core::sheet::{Table, Work, areas};

const GUTTER: f32 = 30.;
const HEAD: f32 = 21.;
const SIDE: f32 = 10.;
const EDGE: f32 = 5.;

pub const FILLS: &[(&str, u32)] = &[
    ("yellow", 0xf0b400),
    ("orange", 0xf47230),
    ("red", 0xe5484d),
    ("pink", 0xd6409f),
    ("violet", 0x7a5af8),
    ("blue", 0x2f7de1),
    ("green", 0x2fa866),
    ("gray", 0x7c8994),
];

const LINKS: &[(u32, u32)] = &[(0x1a66c4, 0x6aaeff), (0x0b7a4b, 0x4fce93), (0x8a3fd1, 0xc59bff), (0xb3470b, 0xffa066), (0xb52a7a, 0xff8cc4)];

pub fn fill_of(name: &str, dark: bool) -> Option<Hsla> {
    let color = FILLS.iter().find(|fill| fill.0 == name).map(|fill| rgb(fill.1)).or_else(|| Rgba::try_from(name).ok())?;
    Some(Hsla::from(color).opacity(if dark { 0.26 } else { 0.24 }))
}

fn link(index: usize, dark: bool) -> Hsla {
    let (light, night) = LINKS[index % LINKS.len()];
    rgb(if dark { night } else { light }).into()
}

pub fn tint(text: &str, runs: &mut Vec<TextRun>, dark: bool) {
    let Some(plain) = runs.first().cloned().filter(|_| runs.len() == 1) else { return };
    let mut at = 0;
    runs.clear();
    for (index, (range, ..)) in areas(text).into_iter().enumerate() {
        if range.start > at {
            runs.push(TextRun { len: range.start - at, ..plain.clone() });
        }
        at = range.end;
        runs.push(TextRun { len: range.len(), color: link(index, dark), ..plain.clone() });
    }
    if at < text.len() {
        runs.push(TextRun { len: text.len() - at, ..plain });
    }
}

struct Cells<'a> {
    table: &'a Table,
    work: Work,
}

impl Lay<'_, '_> {
    pub fn sheet(&mut self, table: Table) {
        let cells = Cells { work: Work::new(&table.grid), table: &table };
        let columns = table.grid.columns();
        let side = self.desk.px(SIDE);
        let stage = self.desk.stage;
        let gutter = if stage { px(0.) } else { self.desk.px(GUTTER) };
        let wide = self.columns(&cells, self.width - gutter);
        let left: Vec<Pixels> = (0..=columns).map(|column| wide[..column].iter().fold(gutter, |sum, one| sum + *one)).collect();
        self.y += self.desk.px(6.);
        let outer = self.y;
        self.y += if stage { px(0.) } else { self.desk.px(HEAD) };
        let mut tops = vec![self.y];
        for row in 0..table.grid.rows.len() {
            let spots = (0..columns).map(|column| Spot { row, column });
            let shaped: Vec<_> = spots.map(|spot| self.one(&cells, spot, Some(wide[spot.column] - side * 2.))).collect();
            let high = shaped.iter().flatten().map(|cell| cell.0.size.height).fold(self.desk.px(24.), Pixels::max) + self.desk.px(EDGE) * 2.;
            for (column, one) in shaped.into_iter().enumerate() {
                self.cell_back(&table, Spot { row, column }, Bounds::new(point(left[column], self.y), size(wide[column], high)));
                let (Some((shaped, align)), Some(src)) = (one, table.cells[row].get(column)) else { continue };
                let room = wide[column] - side * 2.;
                let rest = (room - shaped.size.width).max(px(0.));
                let shift = [px(0.), rest / 2., rest][align as usize];
                let area = Bounds::new(point(left[column] + side + shift, self.y + self.desk.px(EDGE)), size(room - shift, shaped.size.height));
                self.chunks.push(Chunk { src: src.clone(), area, text: Some(shaped) });
            }
            self.y += high;
            tops.push(self.y);
        }
        self.rules(outer, &left, &tops);
        if !stage {
            self.edges(&table, outer, &left, &tops);
        }
        self.marks(&table, &left, &tops);
        self.y += self.desk.px(if stage { 8. } else { 20. });
    }

    fn columns(&mut self, cells: &Cells, room: Pixels) -> Vec<Pixels> {
        let grid = &cells.table.grid;
        let pad = self.desk.px(SIDE) * 2.;
        let fixed: Vec<Option<Pixels>> =
            (0..grid.columns()).map(|column| grid.wide(column).map(|wide| self.desk.px(wide.clamp(30., 900.)))).collect();
        let mut wide = vec![self.desk.px(76.); grid.columns()];
        let most = self.desk.px(300.);
        for row in 0..grid.rows.len() {
            for column in (0..grid.columns()).filter(|column| fixed[*column].is_none()) {
                if let Some((shaped, _)) = self.one(cells, Spot { row, column }, None) {
                    wide[column] = wide[column].max((shaped.size.width + pad + px(1.)).min(most));
                }
            }
        }
        let taken = fixed.iter().flatten().fold(px(0.), |sum, one| sum + *one);
        let mut free: Vec<Pixels> = wide.iter().zip(&fixed).filter(|(_, fixed)| fixed.is_none()).map(|(wide, _)| *wide).collect();
        let least = self.desk.px(60.) * free.len() as f32;
        squeeze(&mut free, (room - taken).max(least));
        let mut free = free.into_iter();
        fixed.into_iter().map(|one| one.or_else(|| free.next()).unwrap_or_default()).collect()
    }

    fn one(&mut self, cells: &Cells, spot: Spot, width: Option<Pixels>) -> Option<(Rc<Shaped>, Align)> {
        let (c, grid) = (self.desk.colors, &cells.table.grid);
        let src: Range<usize> = cells.table.cells[spot.row].get(spot.column)?.clone();
        let plain = Cast::plain(c.text.into());
        let cast = if spot.row == 0 { Cast { weight: 650., ..plain } } else { plain };
        let text = &self.text[src.clone()];
        if self.active(&src) {
            let mode = if grid.is_formula(spot) { Mode::Raw } else { Mode::Show };
            return Some((self.desk.shape(text, cast, width, mode), Align::Left));
        }
        let number = spot.row > 0 && matches!(cells.work.at(spot), Ok(Value::Number(_)) | Err(_));
        let align = if number && grid.aligns[spot.column] == Align::Left { Align::Right } else { grid.aligns[spot.column] };
        let shaped = match grid.shown(&cells.work, spot, comma()) {
            Some(Ok(shown)) => self.desk.stand_in(&shown, Some(src.len()), cast, width, Mode::Raw),
            Some(Err(fault)) => {
                let cast = Cast { color: c.danger.into(), size: 13., ..cast };
                self.desk.stand_in(&fault.to_string(), Some(src.len()), cast, width, Mode::Raw)
            }
            None => self.desk.shape(text, cast, width, Mode::Hide),
        };
        Some((shaped, align))
    }

    fn cell_back(&mut self, table: &Table, spot: Spot, area: Bounds<Pixels>) {
        let c = self.desk.colors;
        if spot.row == 0 {
            self.decos.push(Deco::Fill { area, color: c.code.into(), round: px(0.) });
        }
        if let Some(color) = table.grid.style(spot).fill.and_then(|name| fill_of(&name, c.dark)) {
            self.decos.push(Deco::Fill { area, color, round: px(0.) });
        }
    }

    fn rules(&mut self, outer: Pixels, left: &[Pixels], tops: &[Pixels]) {
        let c = self.desk.colors;
        let (first, last) = (if self.desk.stage { left[0] } else { px(0.) }, left[left.len() - 1]);
        for x in &left[usize::from(self.desk.stage)..left.len() - 1] {
            let area = Bounds::new(point(*x, outer), size(px(1.), self.y - outer));
            self.decos.push(Deco::Fill { area, color: c.line.into(), round: px(0.) });
        }
        for y in &tops[usize::from(self.desk.stage)..tops.len() - 1] {
            let area = Bounds::new(point(first, *y), size(last - first, px(1.)));
            self.decos.push(Deco::Fill { area, color: c.line.into(), round: px(0.) });
        }
        let area = Bounds::new(point(first, outer), size(last - first, self.y - outer));
        self.decos.push(Deco::Frame { area, color: c.track.into(), round: self.desk.px(6.) });
    }

    fn edges(&mut self, table: &Table, outer: Pixels, left: &[Pixels], tops: &[Pixels]) {
        let c = self.desk.colors;
        let here = self.cursor.filter(|cursor| table.range.contains(cursor)).and_then(|cursor| table.spot(cursor));
        let (high, grip) = (self.desk.px(HEAD), self.desk.px(4.));
        let start = table.range.start;
        let cast =
            |on: bool| Cast { size: 11., weight: if on { 650. } else { 450. }, ..Cast::plain(if on { c.accent.into() } else { c.low.into() }) };
        let last = left.len() - 1;
        for column in 0..last {
            let area = Bounds::new(point(left[column + 1] - grip, outer), size(grip * 2., self.y - outer));
            let wide = (left[column + 1] - left[column]) / self.desk.px(1.);
            self.decos.push(Deco::Hot { area, act: Act::Widen(start, column, wide) });
        }
        for column in 0..last {
            let label = self.desk.label(&column_name(column), cast(here.is_some_and(|spot| spot.column == column)));
            let wide = left[column + 1] - left[column];
            self.decos.push(Deco::Label { at: point(left[column] + (wide - label.width()) / 2., outer), line: Box::new(label), high });
            if let Some(cell) = table.cells[0].get(column) {
                let area = Bounds::new(point(left[column], outer), size(wide, high));
                self.decos.push(Deco::Hot { area, act: Act::Column(cell.start) });
            }
        }
        for (row, cells) in table.cells.iter().enumerate() {
            let label = self.desk.label(&(row + 1).to_string(), cast(here.is_some_and(|spot| spot.row == row)));
            let (at, tall) = (point((left[0] - label.width()) / 2., tops[row]), tops[row + 1] - tops[row]);
            self.decos.push(Deco::Label { at, line: Box::new(label), high: tall });
            if let Some(cell) = cells.first() {
                self.decos.push(Deco::Hot { area: Bounds::new(point(px(0.), tops[row]), size(left[0], tall)), act: Act::Row(cell.start) });
            }
        }
        if here.is_some() {
            let below = Bounds::new(point(px(0.), self.y + self.desk.px(3.)), size(left[last], self.desk.px(14.)));
            let beside = Bounds::new(point(left[last] + self.desk.px(5.), outer), size(self.desk.px(16.), self.y - outer));
            for (area, row) in [(below, true), (beside, false)] {
                self.decos.push(Deco::Fill { area, color: c.hover.into(), round: self.desk.px(4.) });
                let side = self.desk.px(11.);
                self.decos.push(Deco::Icon { area: Bounds::centered_at(area.center(), size(side, side)), name: "plus", color: c.low.into() });
                self.decos.push(Deco::Hot { area, act: Act::Grow(start, row) });
            }
        }
    }

    fn marks(&mut self, table: &Table, left: &[Pixels], tops: &[Pixels]) {
        let Some(cursor) = self.cursor.filter(|cursor| table.range.contains(cursor)) else { return };
        let Some((spot, cell)) = table.spot(cursor).and_then(|spot| Some((spot, table.cells.get(spot.row)?.get(spot.column)?.clone()))) else {
            return;
        };
        let bounds = |from: Spot, to: Spot| {
            let end = (to.row.min(tops.len() - 2) + 1, to.column.min(left.len() - 2) + 1);
            (from.row < end.0 && from.column < end.1)
                .then(|| Bounds::from_corners(point(left[from.column], tops[from.row]), point(left[end.1] + px(1.), tops[end.0] + px(1.))))
        };
        let (dark, round) = (self.desk.colors.dark, self.desk.px(2.));
        if table.grid.is_formula(spot) {
            for (index, (_, from, to)) in areas(&self.text[cell]).into_iter().enumerate() {
                if let Some(area) = bounds(from, to) {
                    let color = link(index, dark);
                    self.decos.push(Deco::Fill { area, color: color.opacity(0.1), round });
                    self.decos.push(Deco::Frame { area, color, round });
                }
            }
        }
        if let Some(area) = bounds(spot, spot) {
            let color: Hsla = self.desk.colors.main.into();
            self.decos.push(Deco::Frame { area, color, round });
            self.decos.push(Deco::Frame { area: area.dilate(px(-1.)), color, round });
        }
    }
}
