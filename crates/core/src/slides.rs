use crate::markdown::{Block, lines, plain};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub range: Range<usize>,
    pub title: String,
}

pub fn cuts(text: &str) -> Vec<Cut> {
    let lines = lines(text);
    let level = |block: &Block| if let Block::Heading(level) = block { Some(*level) } else { None };
    let least = lines.iter().filter_map(|line| level(&line.block)).min().unwrap_or(1).max(2);
    let mut out: Vec<Cut> = Vec::new();
    let mut now = Cut { range: 0..0, title: String::new() };
    let mut full = false;
    for line in &lines {
        let next = (line.range.end + 1).min(text.len());
        let heads = level(&line.block).is_some_and(|level| level <= least);
        let breaks = matches!(line.block, Block::Rule | Block::Front);
        if heads || breaks {
            if std::mem::take(&mut full) {
                out.push(now);
            }
            let title = if heads { plain(&text[line.content..line.range.end]).trim().to_string() } else { String::new() };
            now = Cut { range: if heads { line.range.start..next } else { next..next }, title };
            full = heads;
            continue;
        }
        now.range.end = next;
        full |= !text[line.range.clone()].trim().is_empty();
    }
    if full {
        out.push(now);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(text: &str) -> Vec<(&str, String)> {
        cuts(text).into_iter().map(|cut| (text[cut.range].trim(), cut.title)).collect()
    }

    #[test]
    fn headings_and_rules_make_slides() {
        let text = "Intro\n\n# **One**\n\ntext\n\n---\n\nmore\n\n## Two\n### Deep\nend";
        let want = [("Intro", ""), ("# **One**\n\ntext", "One"), ("more", ""), ("## Two\n### Deep\nend", "Two")];
        assert_eq!(parts(text), want.map(|(text, title)| (text, title.to_string())));
    }

    #[test]
    fn the_highest_level_counts() {
        assert_eq!(parts("### A\nx\n#### B\n### C").len(), 2);
        assert_eq!(parts("# A\n## B\n### C").len(), 2);
    }

    #[test]
    fn empty_parts_and_code_are_left_alone() {
        assert_eq!(parts("---\n\n---\n# A\n\n---\n\n").len(), 1);
        assert_eq!(parts("```\n# no\n---\n```").len(), 1);
        assert!(parts("\n  \n").is_empty());
        assert_eq!(parts("---\nwidth: 700\n---\nText"), [("Text", String::new())]);
    }
}
