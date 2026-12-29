use crate::markdown::{Block, Line, cells, lines};
use std::ops::Range;

pub fn spots(text: &str, line: &Line) -> Vec<Range<usize>> {
    match line.block {
        Block::TableRule | Block::TableLook | Block::Open(_) | Block::Close | Block::Gap => Vec::new(),
        Block::TableHead | Block::TableRow => {
            let start = line.range.start;
            cells(&text[line.range.clone()]).into_iter().map(|cell| start + cell.start..start + cell.end).collect()
        }
        Block::Bullet { .. } | Block::Number { .. } | Block::Task { .. } | Block::Quote { .. } | Block::Callout { .. } => {
            std::iter::once(line.content..line.range.end).collect()
        }
        _ => vec![line.range.clone()],
    }
}

pub fn settle(text: &str, at: usize, forward: bool) -> usize {
    let lines = lines(text);
    let index = lines.partition_point(|line| line.range.end < at).min(lines.len() - 1);
    let full = |line: &&Line| !spots(text, line).is_empty();
    let first = lines[..index].iter().rposition(|line| full(&line)).unwrap_or(0);
    let last = lines[index + 1..].iter().position(|line| full(&line)).map_or(lines.len() - 1, |more| index + 1 + more);
    let mut near = lines[first..=last].iter().flat_map(|line| spots(text, line)).collect::<Vec<_>>();
    near.sort_by_key(|spot| spot.start);
    if near.iter().any(|spot| spot.start <= at && at <= spot.end) {
        return at;
    }
    let after = near.iter().find(|spot| spot.start > at).map(|spot| spot.start);
    let before = near.iter().rev().find(|spot| spot.end < at).map(|spot| spot.end);
    let best = if forward { after.or(before) } else { before.or(after) };
    best.unwrap_or(at)
}

fn row(text: &str, at: usize) -> Option<(Line, Vec<Range<usize>>)> {
    let line = lines(text).into_iter().find(|line| line.range.start <= at && at <= line.range.end)?;
    let table = matches!(line.block, Block::TableHead | Block::TableRow);
    table.then(|| (line.clone(), spots(text, &line)))
}

pub fn in_table(text: &str, at: usize) -> bool {
    row(text, at).is_some()
}

pub fn cell_start(text: &str, at: usize) -> usize {
    row(text, at).and_then(|(_, cells)| cells.into_iter().find(|cell| cell.start <= at && at <= cell.end)).map_or(at, |cell| cell.start)
}

pub fn cell_end(text: &str, at: usize) -> usize {
    row(text, at).and_then(|(_, cells)| cells.into_iter().find(|cell| cell.start <= at && at <= cell.end)).map_or(at, |cell| cell.end)
}
