mod memory;

pub use memory::{Memory, Standing, Trace};

use crate::markdown::{Block, Line, What, lines, pairs, pieces, plain};
use std::ops::Range;

pub const TAGS: &[&str] = &["flashcards", "flashcard", "cards", "karten", "karteikarten"];

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub src: String,
    pub offset: usize,
    pub head: String,
    pub front: String,
    pub back: String,
}

pub(crate) fn key(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let hash = words.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

pub fn has_tag(tags: &[String]) -> bool {
    tags.iter().any(|tag| TAGS.contains(&tag.split('/').next().unwrap_or_default().to_lowercase().as_str()))
}

pub fn joint(content: &str) -> Option<(Range<usize>, bool)> {
    let mut parts = None;
    for (at, _) in content.match_indices("::") {
        if content[..at].ends_with(':') {
            continue;
        }
        let long = content[at..].starts_with(":::");
        let range = at..at + 2 + usize::from(long);
        let (left, right) = (&content[..at], &content[range.end..]);
        if left.trim().is_empty() || right.trim().is_empty() || right.starts_with(':') {
            continue;
        }
        let chained = !left.ends_with(' ') && right.split_whitespace().next().is_some_and(|word| word.contains("::"));
        if chained {
            return None;
        }
        let parts = parts.get_or_insert_with(|| pieces(content));
        let free = parts.iter().find(|piece| piece.range.contains(&at));
        if free.is_some_and(|piece| !piece.mark && !piece.style.code && !piece.style.note && piece.target.is_none()) {
            return Some((range, long));
        }
    }
    None
}

struct Finder<'a> {
    text: &'a str,
    rows: Vec<Line>,
    head: String,
    out: Vec<Card>,
}

pub fn find(text: &str, src: &str, blanks: bool) -> Vec<Card> {
    if !text.contains("::") && !text.contains('?') && !blanks {
        return Vec::new();
    }
    let mut finder = Finder { text, rows: lines(text), head: String::new(), out: Vec::new() };
    let mut at = 0;
    while at < finder.rows.len() {
        at = finder.read(at, blanks).max(at + 1);
    }
    finder.out.into_iter().map(|card| Card { src: src.into(), ..card }).collect()
}

impl Finder<'_> {
    fn content(&self, at: usize) -> &str {
        let line = &self.rows[at];
        &self.text[line.content..line.range.end]
    }

    fn add(&mut self, offset: usize, front: &str, back: &str) {
        let (front, back) = (front.trim(), back.trim());
        if front.is_empty() || back.is_empty() {
            return;
        }
        let id = key(&format!("{front}\n\n{back}"));
        self.out.push(Card { id, src: String::new(), offset, head: self.head.clone(), front: front.into(), back: back.into() });
    }

    fn read(&mut self, at: usize, blanks: bool) -> usize {
        let line = self.rows[at].clone();
        let content = self.content(at).to_string();
        match line.block {
            Block::Heading(_) => {
                self.head = plain(&content).trim().to_string();
                return 0;
            }
            Block::Text | Block::Bullet { .. } | Block::Number { .. } | Block::Task { .. } | Block::Quote { .. } => {}
            _ => return 0,
        }
        if let "?" | "??" = content.trim() {
            return self.long(at, content.trim() == "??");
        }
        if let Some((range, both)) = joint(&content) {
            let (front, back) = (&content[..range.start], &content[range.end..]);
            self.add(line.content, front, back);
            if both {
                self.add(line.content, back, front);
            }
        } else if blanks {
            self.gaps(line.content, &content);
        }
        0
    }

    fn ends(&self, at: usize) -> bool {
        let line = &self.rows[at];
        let still = matches!(line.block, Block::Code | Block::Math | Block::Fence { .. } | Block::MathFence);
        !still && (line.hidden() || matches!(line.block, Block::Heading(_) | Block::Front) || self.text[line.range.clone()].trim().is_empty())
    }

    fn long(&mut self, at: usize, both: bool) -> usize {
        let first = (0..at).rev().take_while(|row| !self.ends(*row)).last();
        let last = (at + 1..self.rows.len()).take_while(|row| !self.ends(*row)).last();
        let (Some(first), Some(last)) = (first, last) else { return 0 };
        let part = |from: usize, to: usize| self.text[self.rows[from].range.start..self.rows[to].range.end].to_string();
        let (front, back, offset) = (part(first, at - 1), part(at + 1, last), self.rows[first].content);
        self.add(offset, &front, &back);
        if both {
            self.add(offset, &back, &front);
        }
        last + 1
    }

    fn gaps(&mut self, offset: usize, content: &str) {
        let marks: Vec<_> = pairs(content).into_iter().filter(|pair| pair.what == What::Mark).collect();
        for asked in 0..marks.len() {
            let mut sides = [String::new(), String::new()];
            for (side, shown) in sides.iter_mut().enumerate() {
                let mut from = 0;
                for (index, pair) in marks.iter().enumerate() {
                    if pair.open.start < from {
                        continue;
                    }
                    shown.push_str(&content[from..pair.open.start]);
                    let inner = &content[pair.open.end..pair.close.start];
                    match (index == asked, side) {
                        (true, 0) => shown.push_str("==[…]=="),
                        (true, _) => shown.push_str(&format!("=={inner}==")),
                        _ => shown.push_str(inner),
                    }
                    from = pair.close.end;
                }
                shown.push_str(&content[from..]);
            }
            self.add(offset, &sides[0], &sides[1]);
        }
    }
}

#[cfg(test)]
mod tests;
