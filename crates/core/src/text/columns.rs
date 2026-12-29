use super::Buffer;
use crate::markdown::{Block, Line, Span, Wrap};

const MOST: usize = 6;

fn body(text: &str, lines: &[Line], span: &Span) -> (usize, String) {
    let own = &lines[span.lines.start + 1..span.lines.end];
    let own: Vec<&Line> = own
        .iter()
        .enumerate()
        .filter(|(index, line)| line.block != Block::Gap || *index > 0 && index + 1 < own.len())
        .map(|(_, line)| line)
        .collect();
    match own.first().zip(own.last()) {
        Some((first, last)) => (first.range.start, text[first.range.start..last.range.end].to_string()),
        None => (lines[span.lines.start].range.end, String::new()),
    }
}

impl Buffer {
    pub fn columns(&self) -> Option<usize> {
        let (lines, spans) = self.wraps();
        let at = self.block_of(&lines, &spans)?;
        Some(spans.iter().filter(|span| span.up == Some(at)).count())
    }

    fn block_of(&self, lines: &[Line], spans: &[Span]) -> Option<usize> {
        let index = lines.iter().position(|line| line.range.start <= self.head && self.head <= line.range.end)?;
        spans.iter().rposition(|span| span.wrap == Wrap::Columns && span.lines.contains(&index))
    }

    pub fn set_columns(&mut self, count: usize) {
        let (lines, spans) = self.wraps();
        let Some(at) = self.block_of(&lines, &spans) else { return self.new_columns(count) };
        if count < 2 {
            return self.unwrap(at);
        }
        let old: Vec<(&Span, usize, String)> = spans
            .iter()
            .filter(|span| span.up == Some(at))
            .map(|span| {
                let (start, text) = body(&self.text, &lines, span);
                (span, start, text)
            })
            .collect();
        let here = old.iter().rposition(|(_, start, _)| *start <= self.head).unwrap_or(0);
        let into = old.get(here).map_or(0, |(_, start, _)| self.head - start.min(&self.head));
        let mut parts: Vec<(u32, String)> =
            old.iter().map(|(span, _, text)| (if let Wrap::Column(share) = span.wrap { share } else { 1 }, text.clone())).collect();
        let count = count.min(MOST);
        while parts.len() > count {
            let (_, last) = parts.pop().unwrap_or_default();
            if let Some((_, text)) = parts.last_mut().filter(|_| !last.trim().is_empty()) {
                text.push('\n');
                text.push_str(&last);
            }
        }
        parts.resize(count, (1, String::new()));
        let place = lines[spans[at].lines.start].range.start..lines[spans[at].lines.end].range.end;
        let (new, starts) = write(&parts);
        self.text.replace_range(place.clone(), &new);
        let spot = starts.get(here).map_or(starts[count - 1], |start| start + into);
        self.go(place.start + spot, false);
    }

    fn new_columns(&mut self, count: usize) {
        let chosen = if self.is_empty() { String::new() } else { self.selected().trim_matches('\n').to_string() };
        if !chosen.is_empty() {
            self.insert("");
        }
        let mut parts = vec![(1, String::new()); count.clamp(2, MOST)];
        parts[0].1 = chosen;
        let (new, starts) = write(&parts);
        let end = starts[0] + parts[0].1.len();
        self.put_block(&format!("{new}\n"), end);
    }
}

fn write(parts: &[(u32, String)]) -> (String, Vec<usize>) {
    let mut out = format!("{}\n", Wrap::Columns.open());
    let mut starts = Vec::new();
    for (share, text) in parts {
        let wrap = Wrap::Column(*share);
        out.push('\n');
        starts.push(out.len() + wrap.open().len() + 2);
        out.push_str(&wrap.around(text));
    }
    out.push_str(&format!("\n\n{}", crate::markdown::CLOSE));
    (out, starts)
}
