use super::Buffer;
use crate::markdown::{Block, Line, lines, pieces};
use crate::tasks::{Plan, clean, plan_of, signs, write};
use std::ops::Range;

impl Buffer {
    fn line_with(&self, at: usize) -> Option<Line> {
        lines(&self.text).into_iter().find(|line| line.range.start <= at && at <= line.range.end)
    }

    pub(super) fn signs(&self, at: usize) -> Vec<Range<usize>> {
        let row = self.line(at);
        if self.text[row.clone()].is_ascii() {
            return Vec::new();
        }
        let Some(line) = self.line_with(at).filter(|line| matches!(line.block, Block::Task { .. })) else { return Vec::new() };
        let own = &self.text[line.content..line.range.end];
        signs(own).into_iter().map(|(range, _)| line.content + range.start..line.content + range.end).collect()
    }

    pub fn find_task(&self, near: usize, text: &str) -> Option<usize> {
        let same = |line: &&Line| {
            let own: String = pieces(&self.text[line.content..line.range.end])
                .iter()
                .filter(|piece| !piece.mark)
                .map(|piece| &self.text[line.content..line.range.end][piece.range.clone()])
                .collect();
            matches!(line.block, Block::Task { .. }) && clean(&own) == text
        };
        let all = lines(&self.text);
        let found = all.iter().filter(same).min_by_key(|line| line.content.abs_diff(near));
        found.map(|line| line.content)
    }

    fn swap(&mut self, from: usize, to: usize, new: &str) {
        self.text.replace_range(from..to, new);
        for cursor in [&mut self.anchor, &mut self.head] {
            if *cursor >= to {
                *cursor = *cursor + new.len() - (to - from);
            } else if *cursor > from {
                *cursor = from + new.len();
            }
        }
    }

    pub(super) fn repeat(&mut self, at: usize) {
        let Some(line) = self.line_with(at) else { return };
        let own = self.text[line.range.clone()].to_string();
        let plan = plan_of(&own);
        let Some(next) = plan.next(crate::now().date()).filter(|next| *next != plan) else { return };
        let open = own.replacen("[x]", "[ ]", 1);
        self.swap(line.range.start, line.range.start, &format!("{}\n", write(&open, &next)));
    }

    pub fn plan_at(&self, at: usize) -> Option<Plan> {
        let line = self.line_with(at)?;
        matches!(line.block, Block::Task { .. } | Block::Text | Block::Bullet { .. } | Block::Number { .. })
            .then(|| plan_of(&self.text[line.content..line.range.end]))
    }

    pub fn plan(&mut self, at: usize, plan: &Plan) -> bool {
        let Some(line) = self.line_with(at).filter(|line| line.callout.is_none()) else { return false };
        let own = &self.text[line.range.clone()];
        let front = &own[..own.len() - own.trim_start().len()];
        let content = &self.text[line.content..line.range.end];
        let empty = content.trim().is_empty();
        let (from, lead, rest) = match line.block {
            Block::Task { .. } => (line.content, String::new(), content),
            Block::Text => (line.range.start, format!("{front}- [ ] "), content.trim_start()),
            Block::Bullet { .. } | Block::Number { .. } => (line.content, "[ ] ".into(), content),
            _ => return false,
        };
        let new = format!("{lead}{}", write(rest, plan));
        self.swap(from, line.range.end, &new);
        if empty {
            self.head = from + lead.len();
            self.anchor = self.head;
        }
        true
    }
}
