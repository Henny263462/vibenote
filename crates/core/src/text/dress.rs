use super::Buffer;
use crate::markdown::{Lift, Pair, Style, What, pairs, pieces};
use std::ops::Range;

fn letters(text: &str) -> Vec<(usize, char, Style)> {
    let shown = pieces(text).into_iter().filter(|piece| !piece.mark);
    shown.flat_map(|piece| text[piece.range.clone()].char_indices().map(move |(at, letter)| (piece.range.start + at, letter, piece.style))).collect()
}

fn cut(text: &str, range: &Range<usize>, what: What) -> (String, Range<usize>) {
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    for Pair { open, close, .. } in pairs(text).into_iter().filter(|pair| pair.what == what) {
        if open.end >= range.end || close.start <= range.start {
            continue;
        }
        let (front, back) = (text[open.clone()].to_string(), text[close.clone()].to_string());
        let html = front.starts_with('<');
        if open.end < range.start {
            let place = if html { range.start } else { text[..range.start].trim_end().len() };
            changes.push((place..place, back.clone()));
        } else {
            changes.push((open, String::new()));
        }
        if close.start > range.end {
            let place = if html { range.end } else { text.len() - text[range.end..].trim_start().len() };
            changes.push((place..place, front));
        } else {
            changes.push((close, String::new()));
        }
    }
    changes.sort_by_key(|(place, _)| (place.start, place.end));
    let shift = |edge: usize, own: bool| {
        let before = changes.iter().filter(|(place, _)| place.end < edge || place.end == edge && (own || !place.is_empty()));
        before.fold(edge, |at, (place, new)| at + new.len() - place.len())
    };
    let spot = shift(range.start, true)..shift(range.end, false);
    let (mut out, mut at) = (String::new(), 0);
    for (place, new) in &changes {
        out.push_str(&text[at..place.start]);
        out.push_str(new);
        at = place.end;
    }
    out.push_str(&text[at..]);
    (out, spot)
}

fn paint(text: &str, range: Range<usize>, what: What, style: &Style) -> Option<(String, Range<usize>)> {
    let before = letters(text);
    let inside = |at: usize| range.start <= at && at < range.end;
    let (bare, spot) = cut(text, &range, what);
    let fits = |new: &str| {
        let after = letters(new);
        after.len() == before.len()
            && after.iter().zip(&before).all(|(new, old)| {
                let wanted = if inside(old.0) { style } else { &old.2 };
                let others = What::ALL.iter().filter(|other| **other != what).all(|other| other.same(&new.2, &old.2));
                new.1 == old.1 && others && (what.same(&new.2, wanted) || new.1.is_whitespace())
            })
    };
    let Some((open, close)) = what.signs(style) else { return fits(&bare).then_some((bare, spot)) };
    let whole = format!("{}{open}{}{close}{}", &bare[..spot.start], &bare[spot.clone()], &bare[spot.end..]);
    if fits(&whole) {
        return Some((whole, spot.start + open.len()..spot.end + open.len()));
    }
    let mut out = bare.clone();
    let mut grown = 0;
    let parts: Vec<Range<usize>> = pieces(&bare).into_iter().filter(|piece| !piece.mark).map(|piece| piece.range).collect();
    let parts = parts.into_iter().map(|part| part.start.max(spot.start)..part.end.min(spot.end)).filter(|part| part.start < part.end);
    let parts: Vec<Range<usize>> = parts.filter(|part| !bare[part.clone()].trim().is_empty()).collect();
    for part in parts.iter().rev() {
        out.insert_str(part.end, &close);
        out.insert_str(part.start, &open);
        grown += open.len() + close.len();
    }
    fits(&out).then(|| (out, spot.start..spot.end + grown))
}

impl Buffer {
    fn trimmed(&self, range: Range<usize>) -> Range<usize> {
        let part = &self.text[range.clone()];
        let front = part.len() - part.trim_start().len();
        if front == part.len() { range.start..range.start } else { range.start + front..range.start + part.trim_end().len() }
    }

    pub fn dress(&mut self, what: What, style: Style) {
        if self.is_empty() {
            return self.dress_here(what, style);
        }
        let range = self.range();
        let rows: Vec<Range<usize>> = self
            .touched()
            .iter()
            .filter(|line| !line.grouped() && !line.hidden())
            .map(|line| self.trimmed(line.content.max(range.start)..line.range.end.min(range.end).max(line.content.max(range.start))))
            .filter(|row| !row.is_empty())
            .collect();
        let (mut first, mut last) = (None, None);
        for row in rows.iter().rev() {
            let line = self.line(row.start);
            let from = crate::markdown::lines(&self.text).into_iter().find(|own| own.range == line).map_or(line.start, |own| own.content);
            let body = &self.text[from..line.end];
            let Some((new, spot)) = paint(body, row.start - from..row.end - from, what, &style) else { continue };
            let grown = new.len() as isize - body.len() as isize;
            self.text.replace_range(from..line.end, &new);
            last = Some(last.map_or(from + spot.end, |last: usize| (last as isize + grown) as usize));
            first = Some(from + spot.start);
        }
        if let (Some(first), Some(last)) = (first, last) {
            (self.anchor, self.head) = (first, last);
        }
    }

    fn dress_here(&mut self, what: What, style: Style) {
        let around = self.html(self.head).into_iter().rfind(|pair| pair.what == what && pair.open.end <= self.head && self.head <= pair.close.start);
        let word = self.word_at(self.head);
        let solid = word.start < self.head && self.text[word.clone()].chars().any(char::is_alphanumeric);
        if solid {
            let head = self.head;
            self.select(word.clone());
            self.dress(what, style);
            return self.go((self.anchor + head - word.start).min(self.head), false);
        }
        if let Some(pair) = around {
            self.leave_tags_of(&pair);
        }
        if let Some((open, close)) = what.signs(&style) {
            self.insert(&format!("{open}{close}"));
            let inside = self.head - close.len();
            (self.anchor, self.head) = (inside, inside);
        }
    }

    fn leave_tags_of(&mut self, pair: &Pair) {
        if pair.open.end == pair.close.start {
            self.replace(pair.open.start..pair.close.end, "");
        } else if self.head == pair.close.start {
            self.head = pair.close.end;
        } else {
            let (open, close) = (self.text[pair.open.clone()].to_string(), self.text[pair.close.clone()].to_string());
            self.text.insert_str(self.head, &format!("{close}{open}"));
            self.head += close.len();
        }
        self.anchor = self.head;
    }

    pub fn switch(&mut self, what: What) {
        let now = self.style();
        let mut style = Style::default();
        if match what {
            What::Under => !now.under,
            _ => !now.marked,
        } {
            what.turn_on(&mut style);
        }
        self.dress(what, style);
    }

    pub fn raise(&mut self, lift: Lift) {
        let lift = if self.style().lift == lift { Lift::None } else { lift };
        self.dress(What::Lift, Style { lift, ..Style::default() });
    }

    pub fn undress(&mut self) {
        if self.is_empty() {
            let line = self.current();
            (self.anchor, self.head) = (line.content, line.range.end);
        }
        What::ALL.into_iter().for_each(|what| self.dress(what, Style::default()));
        if !self.selected().contains('\n') {
            self.clear_marks();
        }
    }
}
