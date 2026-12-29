use super::Buffer;
use crate::markdown::{Align, Block, Line, Span, Wrap, lines, spans};
use std::ops::Range;

impl Buffer {
    pub(super) fn wraps(&self) -> (Vec<Line>, Vec<Span>) {
        let lines = if self.text.contains(crate::markdown::CLOSE) { lines(&self.text) } else { Vec::new() };
        let spans = spans(&lines);
        (lines, spans)
    }

    pub(super) fn drop_lines(&mut self, mut gone: Vec<usize>) {
        let all = lines(&self.text);
        gone.sort_unstable();
        gone.dedup();
        for index in gone.into_iter().rev() {
            let own = all[index].range.clone();
            let whole = if own.end < self.text.len() { own.start..own.end + 1 } else { own.start.saturating_sub(1)..own.end };
            for spot in [&mut self.anchor, &mut self.head] {
                *spot = if *spot >= whole.end { *spot - whole.len() } else { (*spot).min(whole.start) };
            }
            self.text.replace_range(whole, "");
        }
    }

    pub(super) fn unwrap(&mut self, at: usize) {
        let (lines, spans) = self.wraps();
        let mut gone = Vec::new();
        for (index, span) in spans.iter().enumerate() {
            if index != at && span.up != Some(at) || (index != at && !matches!(span.wrap, Wrap::Column(_))) {
                continue;
            }
            let Range { start, end } = span.lines;
            gone.extend([start, end]);
            let near = [start + 1, end - 1, end + 1];
            gone.extend(near.into_iter().filter(|line| lines.get(*line).is_some_and(|line| line.block == Block::Gap)));
        }
        self.drop_lines(gone);
    }

    pub(super) fn keep_wraps(&mut self) {
        loop {
            let (lines, spans) = self.wraps();
            let range = self.range();
            let within = |line: usize| range.start <= lines[line].range.start && lines[line].range.end <= range.end;
            let torn = spans.iter().position(|span| within(span.lines.start) != within(span.lines.end));
            match torn {
                Some(at) if matches!(spans[at].wrap, Wrap::Column(_)) => self.unwrap(spans[at].up.unwrap_or(at)),
                Some(at) => self.unwrap(at),
                None => return,
            }
        }
    }

    pub(super) fn leave_wrap(&mut self, forward: bool) -> bool {
        let (lines, spans) = self.wraps();
        let Some(index) = lines.iter().position(|line| line.range.start <= self.head && self.head <= line.range.end) else { return false };
        let own = &lines[index];
        if forward {
            return self.head == own.range.end && lines.get(index + 1).is_some_and(Line::hidden);
        }
        if self.head != own.range.start || index == 0 || !lines[index - 1].hidden() {
            return false;
        }
        let edge = (0..index).rev().find(|line| lines[*line].block != Block::Gap).unwrap_or(0);
        if let Some(at) = spans.iter().position(|span| span.lines.start == edge) {
            let first = spans[at].up.is_none_or(|up| lines[up_line(&spans, up) + 1..edge].iter().all(|line| line.block == Block::Gap));
            match spans[at].wrap {
                Wrap::Column(_) if first => self.unwrap(spans[at].up.unwrap_or(at)),
                Wrap::Column(_) => self.jump(own.range.start.saturating_sub(1), false, false),
                _ => self.unwrap(at),
            }
            return true;
        }
        let start = own.range.start;
        if own.range.is_empty() && index + 1 < lines.len() {
            self.drop_lines(vec![index]);
        }
        self.jump(start.saturating_sub(1), false, false);
        true
    }

    pub(super) fn end_wrap(&mut self) -> bool {
        let (lines, spans) = self.wraps();
        let Some(index) = lines.iter().position(|line| line.range.start <= self.head && self.head <= line.range.end) else { return false };
        let Some(span) = spans.iter().rfind(|span| span.lines.contains(&index)).filter(|span| matches!(span.wrap, Wrap::Align(_))) else {
            return false;
        };
        let last = lines[index + 1..span.lines.end].iter().all(|line| line.block == Block::Gap);
        let more = lines[span.lines.start..index].iter().any(|line| !line.hidden());
        if !last || !more || !lines[index].range.is_empty() {
            return false;
        }
        let gap = lines.get(span.lines.end + 1).filter(|line| line.block == Block::Gap);
        let (place, new) = gap.map_or((lines[span.lines.end].range.end, "\n\n"), |gap| (gap.range.end, "\n"));
        self.text.insert_str(place, new);
        (self.anchor, self.head) = (place + new.len(), place + new.len());
        self.drop_lines(vec![index]);
        true
    }

    fn reach(&self) -> Option<(Vec<Line>, Range<usize>)> {
        let (range, all) = (self.range(), lines(&self.text));
        let hit = |line: &Line| {
            line.range.start <= range.end && range.start <= line.range.end && (range.is_empty() || line.range.start < range.end) && !line.hidden()
        };
        let mut first = all.iter().position(hit)?;
        let mut last = all.iter().rposition(hit)?;
        while first > 0 && all[first].grouped() && all[first - 1].group == all[first].group {
            first -= 1;
        }
        while last + 1 < all.len() && all[last].grouped() && all[last + 1].group == all[last].group {
            last += 1;
        }
        Some((all, first..last + 1))
    }

    pub fn align(&mut self, mut align: Align) {
        let Some((mut all, mut rows)) = self.reach() else { return };
        let home = |spans: &[Span], line: usize| spans.iter().rposition(|span| span.lines.start < line && line < span.lines.end);
        let mut marks = spans(&all);
        let (one, two) = (home(&marks, rows.start), home(&marks, rows.end - 1));
        let same = one.filter(|_| one == two).filter(|at| matches!(marks[*at].wrap, Wrap::Align(_)));
        let mut whole = rows.clone();
        let mut old = Align::Left;
        if let Some(at) = same {
            whole = marks[at].lines.start..marks[at].lines.end + 1;
            if let Wrap::Align(own) = marks[at].wrap {
                old = own;
            }
            if old == align {
                align = Align::Left;
            }
        } else {
            while let Some(at) =
                marks.iter().position(|span| matches!(span.wrap, Wrap::Align(_)) && span.lines.start < rows.end && rows.start <= span.lines.end)
            {
                self.unwrap(at);
                let Some(next) = self.reach() else { return };
                (all, rows) = next;
                (marks, whole) = (spans(&all), rows.clone());
            }
            if home(&marks, rows.start) != home(&marks, rows.end - 1) {
                return;
            }
        }
        let text = |rows: Range<usize>| {
            let own: Vec<&Line> = all[rows].iter().filter(|line| !line.hidden()).collect();
            own.first().zip(own.last()).map(|(first, last)| self.text[first.range.start..last.range.end].to_string())
        };
        let parts = [(text(whole.start..rows.start), old), (text(rows.clone()), align), (text(rows.end..whole.end), old)];
        let (mut out, mut start, mut closed) = (String::new(), 0, false);
        for (index, (part, align)) in parts.into_iter().enumerate() {
            let Some(part) = part else { continue };
            let plain = align == Align::Left;
            if !out.is_empty() {
                out.push_str(if closed && plain { "\n\n" } else { "\n" });
            }
            let wrap = Wrap::Align(align);
            if index == 1 {
                start = out.len() + if plain { 0 } else { wrap.open().len() + 2 };
            }
            out.push_str(&if plain { part } else { wrap.around(&part) });
            closed = !plain;
        }
        let place = all[whole.start].range.start..all[whole.end - 1].range.end;
        let after = all.get(whole.end).is_some_and(|line| line.block == Block::Gap);
        if closed && !after {
            out.push_str(if place.end < self.text.len() { "\n" } else { "\n\n" });
        } else if !closed && after {
            let gap = whole.end;
            self.text.replace_range(all[gap].range.start - 1..all[gap].range.end, "");
        }
        let from = all[rows.start].range.start;
        let shift = |spot: usize| place.start + start + spot.saturating_sub(from);
        let (anchor, head) = (shift(self.anchor), shift(self.head));
        self.text.replace_range(place, &out);
        (self.anchor, self.head) = (self.near(anchor), self.near(head));
    }

    pub fn aligned(&self) -> Align {
        let (lines, spans) = self.wraps();
        let Some(index) = lines.iter().position(|line| line.range.start <= self.head && self.head <= line.range.end) else { return Align::Left };
        let own = spans.iter().rfind(|span| span.lines.contains(&index));
        own.map_or(Align::Left, |span| if let Wrap::Align(align) = span.wrap { align } else { Align::Left })
    }

    pub fn below(&mut self) -> bool {
        let (lines, _) = self.wraps();
        if lines.last().is_none_or(|line| !line.hidden()) {
            return false;
        }
        self.text.push_str("\n\n");
        (self.anchor, self.head) = (self.text.len(), self.text.len());
        true
    }

    pub fn fold(&mut self, at: usize) -> bool {
        let found = lines(&self.text).into_iter().find(|line| line.range.start <= at && at <= line.range.end);
        let Some((line, shut)) = found.and_then(|line| if let Block::Callout { shut, .. } = line.block { Some((line, shut)) } else { None }) else {
            return false;
        };
        let Some(end) = self.text[line.range.clone()].find(']').map(|end| line.range.start + end + 1) else { return false };
        let sign = if shut == Some(true) { "+" } else { "-" };
        let old = end..end + shut.is_some() as usize;
        let grown = 1 - old.len();
        self.text.replace_range(old, sign);
        for spot in [&mut self.anchor, &mut self.head] {
            *spot += if *spot >= end { grown } else { 0 };
        }
        if sign == "-" && self.head > line.range.end + grown {
            let body = lines(&self.text).into_iter().skip_while(|own| own.range.start <= line.range.start).take_while(|own| own.callout.is_some());
            if body.last().is_some_and(|last| self.head <= last.range.end) {
                self.go(line.range.end + grown, false);
            }
        }
        true
    }

    pub fn fold_rows(&mut self, title: &str) {
        if self.is_empty() {
            return self.put_block("> [!section]+ ", 14);
        }
        let Some((all, rows)) = self.reach() else { return };
        let own = all[rows].iter().map(|line| format!("> {}", &self.text[line.range.clone()])).collect::<Vec<_>>().join("\n");
        let (Some(start), Some(end)) = (self.touched().first().map(|line| line.range.start), self.touched().last().map(|line| line.range.end)) else {
            return;
        };
        self.replace(start..end, &format!("> [!section]+ {title}\n{own}"));
        (self.anchor, self.head) = (start + 14, start + 14 + title.len());
    }
}

fn up_line(spans: &[Span], up: usize) -> usize {
    spans[up].lines.start
}
