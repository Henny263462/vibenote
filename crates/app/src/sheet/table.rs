use super::lay::Lay;
use super::shape::{Cast, Mode};
use super::{Chunk, Deco, Shaped};
use gpui::{Bounds, Pixels, point, px, size};
use std::ops::Range;
use std::rc::Rc;
use vibenote_core::chart::is_chart;
use vibenote_core::diagram::is_diagram;
use vibenote_core::markdown::{Align, Block, Line, aligns, cells};
use vibenote_core::sheet::Table;
use vibenote_lang::t;

impl Lay<'_, '_> {
    pub fn group(&mut self, lines: &[Line]) {
        let whole = lines[0].range.start..lines[lines.len() - 1].range.end;
        match &lines[0].block {
            Block::TableHead => self.table(lines),
            Block::MathFence if !self.active(&whole) => self.math(lines, whole),
            Block::Front => self.raw(lines, t("Properties"), self.active(&whole)),
            Block::Fence { language } if is_chart(language) => self.chart(lines, whole),
            Block::Fence { language } if is_diagram(language) => self.diagram(lines, whole),
            Block::Fence { language } => {
                let language = language.clone();
                self.raw(lines, &language, self.active(&whole));
            }
            _ => self.raw(lines, t("Formula"), true),
        }
    }

    fn table(&mut self, lines: &[Line]) {
        if lines.last().is_some_and(|line| line.block == Block::TableLook)
            && let Some(table) = Table::read(self.text, lines)
        {
            return self.sheet(table);
        }
        let c = self.desk.colors;
        let rule = lines.iter().find(|line| line.block == Block::TableRule);
        let aligns = rule.map(|line| aligns(&self.text[line.range.clone()])).unwrap_or_default();
        let rows: Vec<&Line> = lines.iter().filter(|line| line.block != Block::TableRule).collect();
        let parts: Vec<Vec<Range<usize>>> = rows
            .iter()
            .map(|line| {
                let start = line.range.start;
                cells(&self.text[line.range.clone()]).into_iter().map(|cell| start + cell.start..start + cell.end).collect()
            })
            .collect();
        let columns = parts.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return self.raw(lines, t("Table"), true);
        }
        let (side, edge) = (self.desk.px(12.), self.desk.px(6.));
        let mut wide = vec![self.desk.px(40.); columns];
        for (row, cells) in parts.iter().enumerate() {
            for (column, cell) in cells.iter().enumerate() {
                wide[column] = wide[column].max(self.cell(row, cell, None).size.width + px(1.));
            }
        }
        let room = self.width - side * 2. * columns as f32;
        squeeze(&mut wide, room);
        let total = wide.iter().fold(px(0.), |sum, one| sum + *one + side * 2.);
        self.y += self.desk.px(6.);
        let top = self.y;
        for (row, cells) in parts.iter().enumerate() {
            let shaped: Vec<Rc<Shaped>> = cells.iter().enumerate().map(|(column, cell)| self.cell(row, cell, Some(wide[column]))).collect();
            let high = shaped.iter().map(|cell| cell.size.height).fold(self.desk.px(24.), Pixels::max);
            let mut x = px(0.);
            for (column, (cell, shaped)) in cells.iter().zip(shaped).enumerate() {
                let rest = (wide[column] - shaped.size.width).max(px(0.));
                let shift = match aligns.get(column).copied().unwrap_or_default() {
                    Align::Left => px(0.),
                    Align::Center => rest / 2.,
                    Align::Right => rest,
                };
                let area = Bounds::new(point(x + side + shift, self.y + edge), size(wide[column] - shift, shaped.size.height));
                self.chunks.push(Chunk { src: cell.clone(), area, text: Some(shaped) });
                x += wide[column] + side * 2.;
            }
            if row == 0 {
                self.back(Bounds::new(point(px(0.), self.y), size(total, high + edge * 2.)), c.code.into());
            } else {
                let area = Bounds::new(point(px(0.), self.y), size(total, px(1.)));
                self.decos.push(Deco::Fill { area, color: c.line.into(), round: px(0.) });
            }
            self.y += high + edge * 2.;
        }
        let mut x = px(0.);
        for wide in &wide[..columns - 1] {
            x += *wide + side * 2.;
            let area = Bounds::new(point(x, top), size(px(1.), self.y - top));
            self.decos.push(Deco::Fill { area, color: c.line.into(), round: px(0.) });
        }
        let area = Bounds::new(point(px(0.), top), size(total, self.y - top));
        self.decos.push(Deco::Frame { area, color: c.track.into(), round: self.desk.px(8.) });
        self.y += self.desk.px(8.);
    }

    fn cell(&mut self, row: usize, cell: &Range<usize>, width: Option<Pixels>) -> Rc<Shaped> {
        let plain = Cast::plain(self.desk.colors.text.into());
        let cast = if row == 0 { Cast { weight: 650., ..plain } } else { plain };
        let mode = if self.active(cell) { Mode::Show } else { Mode::Hide };
        self.desk.shape(&self.text[cell.clone()], cast, width, mode)
    }
}

pub fn squeeze(wide: &mut [Pixels], room: Pixels) {
    let sum = wide.iter().fold(px(0.), |sum, one| sum + *one);
    if sum <= room || wide.is_empty() {
        return;
    }
    let fair = room / wide.len() as f32;
    let spare = wide.iter().filter(|one| **one < fair).fold(px(0.), |spare, one| spare + fair - *one);
    let needy = wide.iter().filter(|one| **one >= fair).fold(px(0.), |all, one| all + *one - fair).max(px(1.));
    wide.iter_mut().filter(|one| **one >= fair).for_each(|one| *one = fair + spare * ((*one - fair) / needy));
}
