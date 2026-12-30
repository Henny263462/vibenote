mod blocks;
mod columns;
mod dress;
mod find;
mod keys;
mod marks;
pub mod merge;
mod plans;
mod spots;
mod tags;
mod wraps;

pub use blocks::Look;
pub use find::{find, swap};
pub use spots::spots;

use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buffer {
    pub text: String,
    pub anchor: usize,
    pub head: usize,
}

impl Buffer {
    pub fn new(text: impl Into<String>) -> Self {
        let mut buffer = Self { text: text.into(), anchor: 0, head: 0 };
        buffer.go(0, false);
        buffer
    }

    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    pub fn selected(&self) -> &str {
        &self.text[self.range()]
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.anchor = self.near(range.start);
        self.head = self.near(range.end);
    }

    pub fn near(&self, mut at: usize) -> usize {
        at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    pub fn go(&mut self, at: usize, keep: bool) {
        self.head = self.outside(spots::settle(&self.text, self.near(at), true), true);
        if !keep {
            self.anchor = self.head;
        }
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.head) = (0, self.text.len());
    }

    pub fn line(&self, at: usize) -> Range<usize> {
        let start = self.text[..at].rfind('\n').map_or(0, |index| index + 1);
        let end = self.text[at..].find('\n').map_or(self.text.len(), |index| at + index);
        start..end
    }

    pub fn left(&mut self, keep: bool) {
        if !self.is_empty() && !keep {
            let start = self.range().start;
            return self.go(start, false);
        }
        let head = self.over(self.head, false);
        let before = self.text[..head].grapheme_indices(true).next_back().map_or(0, |(index, _)| index);
        self.jump(before, false, keep);
    }

    pub fn right(&mut self, keep: bool) {
        if !self.is_empty() && !keep {
            let end = self.range().end;
            return self.go(end, false);
        }
        let head = self.over(self.head, true);
        if head > self.head && head == self.line(head).end {
            return self.jump(head, true, keep);
        }
        let after = self.text[head..].graphemes(true).next().map_or(head, |letter| head + letter.len());
        self.jump(after, true, keep);
    }

    pub(crate) fn jump(&mut self, at: usize, forward: bool, keep: bool) {
        self.head = self.outside(spots::settle(&self.text, at, forward), forward);
        if !keep {
            self.anchor = self.head;
        }
    }

    pub fn word_left(&mut self, keep: bool) {
        self.jump(self.word_before(self.over(self.head, false)), false, keep);
    }

    pub fn word_right(&mut self, keep: bool) {
        self.jump(self.word_after(self.over(self.head, true)), true, keep);
    }

    fn word_before(&self, at: usize) -> usize {
        let words = self.text[..at].split_word_bound_indices().rev();
        words.filter(|(_, word)| !word.trim_matches([' ', '\t']).is_empty()).map(|(index, _)| index).next().unwrap_or(0)
    }

    fn word_after(&self, at: usize) -> usize {
        let mut end = at;
        for (index, word) in self.text[at..].split_word_bound_indices() {
            end = at + index + word.len();
            if !word.trim_matches([' ', '\t']).is_empty() {
                break;
            }
        }
        end
    }

    pub fn home(&mut self, keep: bool) {
        let line = self.line(self.head);
        self.jump(line.start, true, keep);
    }

    pub fn end(&mut self, keep: bool) {
        let line = self.line(self.head);
        self.jump(self.before_close(line.end), false, keep);
    }

    pub fn word_at(&self, at: usize) -> Range<usize> {
        let at = self.near(at);
        let line = self.line(at);
        let words = self.text[line.clone()].split_word_bound_indices();
        let found = words.map(|(index, word)| line.start + index..line.start + index + word.len()).find(|range| range.start <= at && at < range.end);
        found.unwrap_or(at..at)
    }

    pub fn replace(&mut self, range: Range<usize>, text: &str) {
        let range = self.near(range.start)..self.near(range.end);
        self.text.replace_range(range.clone(), text);
        self.head = range.start + text.len();
        self.anchor = self.head;
    }

    pub fn insert(&mut self, text: &str) {
        if self.is_empty() {
            return self.replace(self.range(), text);
        }
        self.keep_wraps();
        let range = self.range();
        let kept = self.orphans(&range);
        self.replace(range.clone(), &format!("{text}{kept}"));
        self.head = range.start + text.len();
        self.anchor = self.head;
        self.tidy(text.is_empty());
    }

    pub fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let web = text.starts_with("https://") || text.starts_with("http://");
        if web && !self.is_empty() && !text.contains(char::is_whitespace) && !self.selected().contains('\n') {
            let link = format!("[{}]({text})", self.selected());
            return self.insert(&link);
        }
        let cell = spots::in_table(&self.text, self.range().start);
        if !cell && text.contains('\n') {
            self.insert("");
            self.leave_tags();
        }
        self.insert(&if cell { text.trim().replace('\n', " ").replace('|', "\\|") } else { text });
    }

    pub fn backspace(&mut self, word: bool) {
        if self.is_empty() && !self.unwrap_prefix() {
            self.head = self.over(self.head, false);
            self.anchor = self.head;
            if self.leave_wrap(false) {
                return;
            }
            let (old, start) = (self.head, self.line(self.head).start);
            if word {
                self.word_left(true);
            } else {
                self.left(true);
            }
            if spots::in_table(&self.text, old) && self.head < start.max(spots::cell_start(&self.text, old)) {
                self.anchor = self.head;
                return;
            }
            if self.head < start && !spots::in_table(&self.text, old) && spots::in_table(&self.text, self.head) {
                if self.line(old).is_empty() {
                    self.text.remove(start - 1);
                }
                self.anchor = self.head;
                return;
            }
        }
        if !self.is_empty() {
            self.insert("");
        }
    }

    pub fn delete(&mut self, word: bool) {
        if self.is_empty() {
            self.head = self.over(self.head, true);
            self.anchor = self.head;
            if self.leave_wrap(true) {
                return;
            }
            let old = self.head;
            if word {
                self.word_right(true);
            } else {
                self.right(true);
            }
            if spots::in_table(&self.text, old) && self.head > spots::cell_end(&self.text, old) {
                self.head = self.anchor;
                return;
            }
            if !spots::in_table(&self.text, old) && spots::in_table(&self.text, self.head) {
                let line = self.line(old);
                if line.is_empty() {
                    self.text.remove(line.start);
                }
                self.go(old, false);
                return;
            }
        }
        if !self.is_empty() {
            self.insert("");
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod layouts;
