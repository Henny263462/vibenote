mod edit;
mod read;
mod sums;
mod typing;
mod walk;
mod words;
mod write;

pub use edit::Editor;
pub use read::read;
pub use walk::Place;
pub use write::{CARET, write};

use crate::markdown::{Block, Target, lines, pieces};
use std::ops::Range;

pub type Row = Vec<Atom>;

#[derive(Clone, Debug, PartialEq)]
pub struct Atom {
    pub face: Face,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Sign(String),
    Raw(String),
    Fraction,
    Root,
    Grade,
    Up,
    Down,
    Both,
    Fence(String, String),
    Big(String),
    Limit(String),
    Over(String),
    Table(String, usize),
}

impl Atom {
    pub fn sign(text: impl Into<String>) -> Self {
        Self { face: Face::Sign(text.into()), rows: Vec::new() }
    }

    pub fn new(face: Face, rows: Vec<Row>) -> Self {
        Self { face, rows }
    }

    pub fn is(&self, text: &str) -> bool {
        matches!(&self.face, Face::Sign(own) if own == text)
    }

    pub fn letter(&self) -> Option<char> {
        let Face::Sign(text) = &self.face else { return None };
        let mut letters = text.chars();
        letters.next().filter(|letter| letters.next().is_none() && (letter.is_alphabetic() || *letter == '\\'))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub whole: Range<usize>,
    pub inner: Range<usize>,
    pub display: bool,
}

pub fn around(text: &str, at: usize) -> Option<Found> {
    let all = lines(text);
    let index = all.iter().position(|line| line.range.start <= at && at <= line.range.end)?;
    let line = &all[index];
    match line.block {
        Block::Math | Block::MathFence => {
            let group = || all.iter().filter(|other| other.group == line.group);
            let whole = group().next()?.range.start..group().next_back()?.range.end;
            let body = &text[whole.clone()];
            let start = whole.start + body.find("$$")? + 2;
            let end = whole.start + body.rfind("$$").filter(|end| whole.start + end >= start)?;
            Some(Found { inner: trimmed(text, start..end), whole, display: true })
        }
        Block::Code | Block::Fence { .. } | Block::Front => None,
        Block::Embed if text[line.range.clone()].trim().starts_with("$$") => {
            let body = &text[line.range.clone()];
            let start = line.range.start + body.find("$$")? + 2;
            let end = line.range.start + body.rfind("$$")?;
            Some(Found { whole: line.range.clone(), inner: trimmed(text, start..end), display: true })
        }
        _ => {
            let from = line.content;
            let content = &text[from..line.range.end];
            let ranges = pieces(content).into_iter().filter(|piece| matches!(piece.target, Some(Target::Math(_)))).map(|piece| piece.range);
            let whole = ranges.map(|range| from + range.start..from + range.end).find(|range| range.start <= at && at <= range.end)?;
            let body = &text[whole.clone()];
            let sides = body.bytes().take_while(|byte| *byte == b'$').count().min(body.len() / 2);
            let inner = whole.start + sides..whole.end - sides;
            Some(Found { whole, inner, display: false })
        }
    }
}

fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let part = &text[range.clone()];
    let front = part.len() - part.trim_start().len();
    if front == part.len() { range.start..range.end } else { range.start + front..range.start + part.trim_end().len() }
}

#[cfg(test)]
mod tests;
