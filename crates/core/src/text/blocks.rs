use super::Buffer;
use crate::markdown::{Block, Line, lines};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Text,
    Heading(u8),
    Bullet,
    Number,
    Task,
    Quote,
}

impl Look {
    pub fn of(block: &Block) -> Self {
        match block {
            Block::Heading(level) => Self::Heading(*level),
            Block::Bullet { .. } => Self::Bullet,
            Block::Number { .. } => Self::Number,
            Block::Task { .. } => Self::Task,
            Block::Quote { .. } | Block::Callout { .. } => Self::Quote,
            _ => Self::Text,
        }
    }
}

impl Buffer {
    pub fn look(&self) -> Look {
        Look::of(&self.current().block)
    }

    pub fn set_look(&mut self, look: Look) {
        let all = self
            .touched()
            .iter()
            .filter(|line| !line.hidden() && (line.content < line.range.end || self.is_empty()))
            .all(|line| Look::of(&line.block) == look);
        let look = if all { Look::Text } else { look };
        self.edit_lines(|line, text| {
            if line.grouped() || line.hidden() {
                return text.to_string();
            }
            let body = &text[line.content - line.range.start..];
            let indent: String = text.chars().take_while(|letter| matches!(letter, ' ' | '\t')).collect();
            match look {
                Look::Text => body.to_string(),
                Look::Heading(level) => format!("{} {body}", "#".repeat(level as usize)),
                Look::Bullet => format!("{indent}- {body}"),
                Look::Number => format!("{indent}1. {body}"),
                Look::Task => format!("{indent}- [ ] {body}"),
                Look::Quote => format!("> {body}"),
            }
        });
    }

    pub(super) fn within(&self, line: &Line) -> Line {
        lines(&self.text[line.content..line.range.end]).swap_remove(0)
    }

    pub fn tick(&mut self, at: usize) -> bool {
        let Some(line) = lines(&self.text).into_iter().find(|line| line.range.start <= at && at <= line.range.end) else { return false };
        let (block, from) = if line.callout.is_some() { (self.within(&line).block, line.content) } else { (line.block.clone(), line.range.start) };
        let Block::Task { state, .. } = block else { return false };
        let Some(open) = self.text[from..line.range.end].find('[') else { return false };
        let place = from + open + 1;
        let new = if state == ' ' { "x" } else { " " };
        self.text.replace_range(place..place + state.len_utf8(), new);
        let shrunk = state.len_utf8() - 1;
        for cursor in [&mut self.anchor, &mut self.head] {
            if *cursor > place {
                *cursor -= shrunk;
            }
        }
        if state == ' ' {
            self.repeat(place);
        }
        true
    }

    fn outer(&self) -> Range<usize> {
        let line = self.line(self.head);
        let lines = lines(&self.text);
        let Some(own) = lines.iter().find(|own| own.range.start == line.start).map(|own| own.group) else { return line };
        let group: Vec<_> = lines.iter().filter(|other| other.group == own).collect();
        match (group.first(), group.last()) {
            (Some(first), Some(last)) if matches!(first.block, Block::Fence { .. } | Block::MathFence) => first.range.start..last.range.end,
            _ => line,
        }
    }

    pub fn put_block(&mut self, text: &str, cursor: usize) {
        let line = self.outer();
        let blank = self.text[line.clone()].trim().is_empty();
        let place = if blank { line.start } else { line.end };
        let front = if blank { "" } else { "\n" };
        let old = if blank { line } else { place..place };
        let back = if self.text[old.end..].is_empty() { "\n" } else { "" };
        self.replace(old, &format!("{front}{text}{back}"));
        self.go(place + front.len() + cursor, false);
    }
}
