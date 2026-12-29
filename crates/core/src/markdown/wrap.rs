use super::block::{Block, Line};
use super::html::value;
use super::table::Align;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Align(Align),
    Columns,
    Column(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub wrap: Wrap,
    pub lines: Range<usize>,
    pub up: Option<usize>,
}

pub const CLOSE: &str = "</div>";

impl Wrap {
    fn read(line: &str) -> Option<Self> {
        let inner = line.strip_prefix("<div")?.strip_suffix('>')?;
        if !inner.starts_with(' ') || inner.contains('<') {
            return None;
        }
        let css = |key: &str| {
            let pairs = value(inner, "style")?.split(';').filter_map(|pair| pair.split_once(':'));
            pairs.map(|(name, own)| (name.trim(), own.trim())).find(|(name, _)| *name == key).map(|(_, own)| own)
        };
        if value(inner, "class").is_some_and(|class| class.split_whitespace().any(|name| name == "columns")) {
            return Some(Self::Columns);
        }
        if let Some(share) = css("flex") {
            return Some(Self::Column(share.split(' ').next()?.parse::<f32>().ok().filter(|share| *share >= 1.)? as u32));
        }
        match value(inner, "align").or_else(|| css("text-align"))? {
            "center" => Some(Self::Align(Align::Center)),
            "right" => Some(Self::Align(Align::Right)),
            "left" => Some(Self::Align(Align::Left)),
            _ => None,
        }
    }

    pub fn open(self) -> String {
        match self {
            Self::Align(Align::Left) => "<div align=\"left\">".into(),
            Self::Align(Align::Center) => "<div align=\"center\">".into(),
            Self::Align(Align::Right) => "<div align=\"right\">".into(),
            Self::Columns => "<div class=\"columns\" style=\"display: flex; gap: 24px\">".into(),
            Self::Column(share) => format!("<div style=\"flex: {share}\">"),
        }
    }

    pub fn around(self, text: &str) -> String {
        format!("{}\n\n{text}\n\n{CLOSE}", self.open())
    }
}

pub(super) fn mark(text: &str, lines: &mut [Line]) {
    let row = |line: &Line| text[line.range.clone()].trim_end();
    let free = |line: &Line| line.block == Block::Text;
    let mut open: Vec<(usize, Option<Wrap>)> = Vec::new();
    let mut found: Vec<(usize, usize, Wrap)> = Vec::new();
    for (index, line) in lines.iter().enumerate().filter(|(_, line)| free(line)) {
        let own = row(line);
        if own == CLOSE {
            if let Some((start, Some(wrap))) = open.pop() {
                found.push((start, index, wrap));
            }
        } else if own.starts_with("<div") && !own.contains("</div") {
            let within = matches!(open.last(), Some((_, Some(Wrap::Columns))));
            open.push((index, Wrap::read(own).filter(|wrap| matches!(wrap, Wrap::Column(_)) == within)));
        }
    }
    for (start, end, wrap) in found {
        lines[start].block = Block::Open(wrap);
        lines[end].block = Block::Close;
    }
    for index in 0..lines.len() {
        let blank = free(&lines[index]) && row(&lines[index]).is_empty();
        if !blank || index == 0 {
            continue;
        }
        let edge = |block: Option<&Block>| matches!(block, None | Some(Block::Open(_) | Block::Close));
        let next = lines.get(index + 1).map(|line| &line.block);
        let gap = match lines[index - 1].block {
            Block::Open(Wrap::Columns) => true,
            Block::Open(_) => !edge(next),
            Block::Close => next.is_some_and(|next| *next != Block::Close) || next.is_some_and(|_| inside(lines, index)),
            _ => next == Some(&Block::Close),
        };
        if gap {
            lines[index].block = Block::Gap;
        }
    }
}

fn inside(lines: &[Line], at: usize) -> bool {
    let depth = lines[..at].iter().fold(0, |depth, line| match line.block {
        Block::Open(_) => depth + 1,
        Block::Close => depth - 1,
        _ => depth,
    });
    depth > 0
}

pub fn spans(lines: &[Line]) -> Vec<Span> {
    let mut open: Vec<usize> = Vec::new();
    let mut out: Vec<Span> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        match line.block {
            Block::Open(wrap) => {
                out.push(Span { wrap, lines: index..index, up: open.last().copied() });
                open.push(out.len() - 1);
            }
            Block::Close => {
                if let Some(at) = open.pop() {
                    out[at].lines.end = index;
                }
            }
            _ => {}
        }
    }
    out
}
