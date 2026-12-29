mod data;
mod plan;
mod scale;
#[cfg(test)]
mod tests;

pub use data::{Data, MOST, Series, tables};
pub use plan::{KINDS, Kind, Plan, Trait};
pub use scale::Scale;

use crate::markdown::{Block, lines};
use std::ops::Range;

pub const LANGUAGE: &str = "chart";

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub whole: Range<usize>,
    pub inner: Range<usize>,
}

pub fn charts(text: &str) -> Vec<Found> {
    fences(text, is_chart)
}

pub fn fences(text: &str, wanted: fn(&str) -> bool) -> Vec<Found> {
    let lines = lines(text);
    let mut out = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.group != index || !matches!(&line.block, Block::Fence { language } if wanted(language)) {
            continue;
        }
        let last = lines[index..].iter().take_while(|next| next.group == line.group).last().unwrap_or(line);
        let start = (line.range.end + 1).min(last.range.end);
        let closed = last.range.start > line.range.start && matches!(last.block, Block::Fence { .. });
        let end = if closed { last.range.start - 1 } else { last.range.end };
        out.push(Found { whole: line.range.start..last.range.end, inner: start..end.max(start) });
    }
    out
}

impl Found {
    pub fn put(&self, text: &str, plan: &Plan) -> String {
        let front = if text[..self.inner.start].ends_with('\n') { "" } else { "\n" };
        let back = if self.inner.end == text.len() || text[self.inner.end..].starts_with('\n') { "" } else { "\n" };
        format!("{front}{}{back}", plan.write())
    }
}

pub fn is_chart(language: &str) -> bool {
    [LANGUAGE, "diagramm"].contains(&language.trim().to_lowercase().as_str())
}

pub fn without(text: &str) -> String {
    let mut out = text.to_string();
    for found in charts(text).into_iter().rev() {
        let title = Plan::read(&text[found.inner.clone()]).title;
        out.replace_range(found.whole, &if title.is_empty() { title } else { format!("*{title}*") });
    }
    out
}
