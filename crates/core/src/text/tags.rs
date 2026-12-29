use super::Buffer;
use crate::markdown::{Pair, Style, lines, pairs, pieces};
use std::ops::Range;

fn prose(text: &str, at: usize) -> Option<Range<usize>> {
    let start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let end = text[at..].find('\n').map_or(text.len(), |index| at + index);
    if !text[start..end].contains('<') {
        return None;
    }
    let line = lines(text).into_iter().find(|line| line.range.start == start)?;
    let table = matches!(line.block, crate::markdown::Block::TableHead | crate::markdown::Block::TableRow);
    (!line.grouped() || table).then_some(start..end)
}

fn moved(range: &Range<usize>, by: usize) -> Range<usize> {
    range.start + by..range.end + by
}

impl Buffer {
    pub(super) fn html(&self, at: usize) -> Vec<Pair> {
        let Some(line) = prose(&self.text, at) else { return Vec::new() };
        let own = &self.text[line.clone()];
        let found = pairs(own).into_iter().filter(|pair| own[pair.open.clone()].starts_with('<'));
        found.map(|pair| Pair { open: moved(&pair.open, line.start), close: moved(&pair.close, line.start), ..pair }).collect()
    }

    fn tags(&self, at: usize) -> Vec<Range<usize>> {
        self.html(at).into_iter().flat_map(|pair| [pair.open, pair.close]).collect()
    }

    pub(super) fn over(&self, mut at: usize, forward: bool) -> usize {
        let tags = self.tags(at);
        let next = |at: usize| tags.iter().find(|tag| if forward { tag.start == at } else { tag.end == at });
        while let Some(tag) = next(at) {
            at = if forward { tag.end } else { tag.start };
        }
        at
    }

    pub(super) fn outside(&self, at: usize, forward: bool) -> usize {
        let tag = self.tags(at).into_iter().chain(self.signs(at)).find(|tag| tag.start < at && at < tag.end);
        tag.map_or(at, |tag| if forward { tag.end } else { tag.start })
    }

    pub(super) fn before_close(&self, at: usize) -> usize {
        let pairs = self.html(at);
        let mut at = at;
        while let Some(pair) = pairs.iter().find(|pair| pair.close.end == at) {
            at = pair.close.start;
        }
        at
    }

    fn holding(&self, at: usize) -> Vec<Pair> {
        self.html(at).into_iter().filter(|pair| pair.open.end <= at && at <= pair.close.start).collect()
    }

    pub(super) fn leave_tags(&mut self) -> bool {
        let line = self.line(self.head);
        let old = self.head;
        if self.over(self.head, true) == line.end {
            self.head = line.end;
        } else {
            let pairs = self.holding(self.head);
            let close: String = pairs.iter().rev().map(|pair| &self.text[pair.close.clone()]).collect();
            let open: String = pairs.iter().map(|pair| &self.text[pair.open.clone()]).collect();
            self.text.insert_str(self.head, &format!("{close}{open}"));
            self.head += close.len();
        }
        self.anchor = self.head;
        self.head > old && self.head < self.line(self.head).end
    }

    pub(super) fn orphans(&self, range: &Range<usize>) -> String {
        let mut pairs = self.html(range.start);
        if self.selected().contains('\n') {
            pairs.extend(self.html(range.end));
        }
        let within = |tag: &Range<usize>| range.start <= tag.start && tag.end <= range.end;
        let mut kept: Vec<Range<usize>> = Vec::new();
        for pair in pairs {
            match (within(&pair.open), within(&pair.close)) {
                (true, false) => kept.push(pair.open),
                (false, true) => kept.push(pair.close),
                _ => {}
            }
        }
        kept.sort_by_key(|tag| tag.start);
        kept.dedup();
        kept.into_iter().map(|tag| &self.text[tag]).collect()
    }

    pub fn tidy(&mut self, all: bool) -> bool {
        let mut changed = false;
        let mut from = 0;
        while let Some(at) = self.text[from..].find("></").map(|at| from + at + 1) {
            from = at;
            let empty = self.html(at).into_iter().find(|pair| pair.open.end == at && pair.close.start == at);
            let Some(pair) = empty.filter(|_| all || self.head != at) else { continue };
            let whole = pair.open.start..pair.close.end;
            for spot in [&mut self.anchor, &mut self.head] {
                *spot = if *spot >= whole.end { *spot - whole.len() } else { (*spot).min(whole.start) };
            }
            self.text.replace_range(whole.clone(), "");
            from = whole.start.saturating_sub(1);
            while !self.text.is_char_boundary(from) {
                from -= 1;
            }
            changed = true;
        }
        changed
    }

    pub fn style(&self) -> Style {
        let line = self.line(self.head);
        let at = self.range().end - line.start.min(self.range().end);
        let at = if self.is_empty() { self.head - line.start } else { at };
        let mut text = self.text[line].to_string();
        text.insert(at.min(text.len()), 'x');
        pieces(&text).into_iter().find(|piece| piece.range.contains(&at)).map_or(Style::default(), |piece| piece.style)
    }
}
