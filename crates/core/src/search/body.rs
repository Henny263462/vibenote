use super::fold::{fold, places};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Text,
    Head,
    Open,
    Done,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub part: usize,
    pub offset: usize,
    pub look: Look,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
    pub rows: Vec<Row>,
    pub fold: String,
}

const SHOWN: usize = 150;

impl Body {
    pub fn new(rows: Vec<Row>) -> Self {
        let rows: Vec<Row> = rows.into_iter().filter(|row| !row.text.trim().is_empty()).collect();
        let mut text = String::with_capacity(rows.iter().map(|row| row.text.len() + 1).sum());
        for row in &rows {
            text.push_str(&fold(&row.text).replace('\n', " "));
            text.push('\n');
        }
        Self { rows, fold: text }
    }

    pub fn of(text: &str) -> Self {
        let row = |(offset, line): (usize, &str)| Row { offset, text: line.split_whitespace().collect::<Vec<_>>().join(" "), ..Row::default() };
        let mut at = 0;
        let lines = text.split_inclusive('\n').map(|line| {
            at += line.len();
            (at - line.len(), line)
        });
        Self::new(lines.map(row).collect())
    }

    pub fn lines(&self) -> impl Iterator<Item = (&Row, &str)> {
        self.rows.iter().zip(self.fold.lines())
    }
}

pub fn count(text: &str, forms: &[String]) -> f32 {
    let whole = |at: usize, word: &str| {
        let before = text[..at].chars().next_back().is_none_or(|letter| !letter.is_alphanumeric());
        let after = text[at + word.len()..].chars().next().is_none_or(|letter| !letter.is_alphanumeric());
        0.4 + before as u8 as f32 * 0.4 + (before && after) as u8 as f32 * 0.2
    };
    let one =
        |form: &String| if form.is_empty() { 0. } else { text.match_indices(form.as_str()).take(40).map(|(at, _)| whole(at, form)).sum::<f32>() };
    forms.iter().map(one).fold(0., f32::max)
}

pub fn excerpt(text: &str, words: &[String], patterns: &[regex::Regex]) -> (String, Vec<Range<usize>>) {
    let text = text.trim();
    let first = marks(text, words, patterns).first().map_or(0, |range| range.start);
    let start = text[..first].char_indices().rev().nth(44).map_or(0, |(index, _)| index);
    let start = if start == 0 { 0 } else { text[start..first].find(' ').map_or(start, |space| start + space + 1) };
    let end = text[start..].char_indices().nth(SHOWN).map_or(text.len(), |(index, _)| start + index);
    let front = if start > 0 { "…" } else { "" };
    let line = format!("{front}{}{}", &text[start..end], if end < text.len() { "…" } else { "" });
    let marks = marks(&line, words, patterns);
    (line, marks)
}

fn marks(text: &str, words: &[String], patterns: &[regex::Regex]) -> Vec<Range<usize>> {
    let (fold, spots) = places(text);
    let next = |at: usize| text[at..].chars().next().map_or(at, |letter| at + letter.len_utf8());
    let mut out: Vec<Range<usize>> = Vec::new();
    for word in words.iter().filter(|word| !word.is_empty()) {
        out.extend(fold.match_indices(word.as_str()).map(|(at, _)| spots[at]..next(spots[at + word.len() - 1])));
    }
    out.extend(patterns.iter().flat_map(|pattern| pattern.find_iter(text)).map(|found| found.range()).filter(|range| !range.is_empty()));
    out.sort_by_key(|mark| (mark.start, std::cmp::Reverse(mark.end)));
    let mut joined: Vec<Range<usize>> = Vec::new();
    for mark in out {
        match joined.last_mut() {
            Some(last) if mark.start <= last.end => last.end = last.end.max(mark.end),
            _ => joined.push(mark),
        }
    }
    joined
}
