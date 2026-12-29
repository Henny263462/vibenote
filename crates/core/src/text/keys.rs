use super::{Buffer, spots};
use crate::markdown::{Align, Block, Line, aligns, cells, lines, tidy};

const STEP: &str = "    ";

impl Buffer {
    pub(crate) fn current(&self) -> Line {
        let lines = lines(&self.text);
        let index = lines.partition_point(|line| line.range.end < self.head);
        lines[index.min(lines.len() - 1)].clone()
    }

    pub(super) fn unwrap_prefix(&mut self) -> bool {
        let line = self.current();
        if self.head != line.content || line.content == line.range.start || matches!(line.block, Block::Heading(_)) {
            return false;
        }
        let depth = match line.block {
            Block::Bullet { depth } | Block::Number { depth, .. } | Block::Task { depth, .. } => depth,
            _ => 0,
        };
        if depth > 0 {
            self.shift(true);
        } else {
            self.replace(line.range.start..line.content, "");
            self.renumber();
        }
        true
    }

    pub fn enter(&mut self, plain: bool) {
        if !self.is_empty() {
            self.insert("");
        }
        let line = self.current();
        let text = self.text[line.range.clone()].to_string();
        let empty = line.content == line.range.end;
        let indent: String = text.chars().take_while(|letter| matches!(letter, ' ' | '\t')).collect();
        let prefix = match &line.block {
            _ if plain => String::new(),
            Block::Bullet { .. } => text[..line.content - line.range.start].to_string(),
            Block::Task { .. } => format!("{indent}{} [ ] ", &text[indent.len()..indent.len() + 1]),
            Block::Number { number, .. } => {
                let mark = &text[line.content - line.range.start - 2..line.content - line.range.start];
                format!("{indent}{}{mark}", number + 1)
            }
            Block::Quote { .. } => text[..line.content - line.range.start].to_string(),
            Block::Callout { .. } => "> ".into(),
            Block::Code => indent,
            Block::TableHead | Block::TableRow => return self.new_row(&line),
            _ => String::new(),
        };
        let list = matches!(line.block, Block::Bullet { .. } | Block::Task { .. } | Block::Number { .. } | Block::Quote { .. });
        if empty && list && !plain && self.unwrap_prefix() {
            return;
        }
        self.insert(&format!("\n{prefix}"));
        self.renumber();
    }

    fn new_row(&mut self, line: &Line) {
        let row = &self.text[line.range.clone()];
        let count = cells(row).len();
        if line.block == Block::TableRow && cells(row).iter().all(|cell| cell.is_empty()) {
            let range = line.range.clone();
            self.replace(range, "");
            return;
        }
        let rows = lines(&self.text);
        let head = line.block == Block::TableHead;
        let after = if head { rows.iter().find(|row| row.group == line.group && row.block == Block::TableRule) } else { Some(line) };
        let end = after.map_or(line.range.end, |line| line.range.end);
        let new = format!("\n|{}", "  |".repeat(count));
        self.replace(end..end, &new);
        self.go(end + 3, false);
    }

    pub fn tab(&mut self, back: bool) {
        let line = self.current();
        match line.block {
            Block::TableHead | Block::TableRow => self.next_cell(&line, back),
            Block::Bullet { .. } | Block::Number { .. } | Block::Task { .. } => self.shift(back),
            _ if !self.is_empty() && self.selected().contains('\n') => self.shift(back),
            _ if back => self.shift(true),
            Block::Code => self.insert(STEP),
            _ => self.insert("\t"),
        }
    }

    fn next_cell(&mut self, line: &Line, back: bool) {
        let rows = lines(&self.text);
        let mut cells = Vec::new();
        for row in rows.iter().filter(|row| row.group == line.group) {
            cells.extend(spots(&self.text, row));
        }
        let inside = cells.iter().any(|cell| cell.start <= self.head && self.head <= cell.end);
        let passed = cells.iter().filter(|cell| cell.start <= self.head).count();
        let next = if back { passed.checked_sub(if inside { 2 } else { 1 }) } else { Some(passed) };
        match next.and_then(|next| cells.get(next)) {
            Some(cell) => (self.anchor, self.head) = (cell.start, cell.end),
            None if !back => {
                let last = rows.iter().rfind(|row| row.group == line.group).cloned();
                if let Some(last) = last {
                    self.go(last.range.end, false);
                    self.new_row(&last);
                }
            }
            None => {}
        }
    }

    pub(super) fn touched(&self) -> Vec<Line> {
        let range = self.range();
        let hit = |line: &Line| line.range.start <= range.end && range.start <= line.range.end && (range.is_empty() || line.range.start < range.end);
        lines(&self.text).into_iter().filter(hit).collect()
    }

    pub(super) fn edit_lines(&mut self, change: impl Fn(&Line, &str) -> String) {
        let touched = self.touched();
        let (Some(first), Some(last)) = (touched.first(), touched.last()) else { return };
        let (single, tail) = (self.is_empty(), last.range.end - self.range().end.min(last.range.end));
        let whole = first.range.start..last.range.end;
        let new: Vec<String> = touched.iter().map(|line| change(line, &self.text[line.range.clone()])).collect();
        let new = new.join("\n");
        self.text.replace_range(whole.clone(), &new);
        let end = whole.start + new.len();
        self.head = self.near(end.saturating_sub(tail).max(whole.start));
        self.anchor = if single { self.head } else { whole.start };
        if single {
            self.go(self.head, false);
        }
        self.renumber();
    }

    pub fn shift(&mut self, back: bool) {
        self.edit_lines(|_, text| {
            if !back {
                return if text.is_empty() { String::new() } else { format!("{STEP}{text}") };
            }
            let spaces = text.chars().take_while(|letter| *letter == ' ').count().min(STEP.len());
            text.strip_prefix('\t').unwrap_or(&text[spaces..]).to_string()
        });
    }

    pub fn renumber(&mut self) {
        let mut open: Vec<Option<usize>> = Vec::new();
        let mut lists: Vec<u32> = Vec::new();
        let mut found: Vec<(Line, usize)> = Vec::new();
        for line in lines(&self.text) {
            match line.block {
                Block::Number { depth, number } => {
                    open.resize(depth as usize + 1, None);
                    let list = *open[depth as usize].get_or_insert_with(|| {
                        lists.push(number);
                        lists.len() - 1
                    });
                    lists[list] = lists[list].min(number);
                    found.push((line, list));
                }
                Block::Bullet { depth } | Block::Task { depth, .. } => open.truncate(depth as usize),
                Block::Text if self.text[line.range.clone()].starts_with([' ', '\t']) => {}
                _ => open.clear(),
            }
        }
        let mut changes = Vec::new();
        for (line, list) in found {
            let text = &self.text[line.range.clone()];
            let start = line.range.start + text.len() - text.trim_start().len();
            let digits = text.trim_start().bytes().take_while(u8::is_ascii_digit).count();
            let wanted = lists[list].to_string();
            lists[list] += 1;
            if self.text[start..start + digits] != wanted {
                changes.push((start..start + digits, wanted));
            }
        }
        for (range, new) in changes.into_iter().rev() {
            let (old, grown) = (range.end, new.len() as isize - range.len() as isize);
            self.text.replace_range(range, &new);
            for place in [&mut self.anchor, &mut self.head] {
                if *place >= old {
                    *place = (*place as isize + grown) as usize;
                }
            }
        }
    }

    pub fn move_lines(&mut self, down: bool) {
        let touched = self.touched();
        let (Some(first), Some(last)) = (touched.first(), touched.last()) else { return };
        let whole = first.range.start..last.range.end;
        let (anchor, head) = (self.anchor - whole.start.min(self.anchor), self.head - whole.start.min(self.head));
        let block = self.text[whole.clone()].to_string();
        let start = if down {
            if whole.end >= self.text.len() {
                return;
            }
            let next = self.line(whole.end + 1);
            let other = self.text[next.clone()].to_string();
            self.text.replace_range(whole.start..next.end, &format!("{other}\n{block}"));
            whole.start + other.len() + 1
        } else {
            if whole.start == 0 {
                return;
            }
            let above = self.line(whole.start - 1);
            let other = self.text[above.clone()].to_string();
            self.text.replace_range(above.start..whole.end, &format!("{block}\n{other}"));
            above.start
        };
        (self.anchor, self.head) = (self.near(start + anchor), self.near(start + head));
        self.renumber();
    }

    pub fn table(&mut self, change: impl FnOnce(&mut Vec<Vec<String>>, &mut Vec<Align>, usize, usize)) {
        let line = self.current();
        if !line.grouped() || !spots::in_table(&self.text, self.head) {
            return;
        }
        let rows: Vec<Line> = lines(&self.text).into_iter().filter(|row| row.group == line.group).collect();
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return };
        let whole = first.range.start..last.range.end;
        let kinds = rows.iter().find(|row| row.block == Block::TableRule).map(|row| aligns(&self.text[row.range.clone()])).unwrap_or_default();
        let body: Vec<&Line> = rows.iter().filter(|row| row.block != Block::TableRule).collect();
        let row = body.iter().position(|row| row.range == line.range).unwrap_or(0);
        let column = spots(&self.text, &line).iter().position(|cell| cell.start <= self.head && self.head <= cell.end).unwrap_or(0);
        let part =
            |row: &&Line| cells(&self.text[row.range.clone()]).into_iter().map(|cell| self.text[row.range.clone()][cell].to_string()).collect();
        let mut table: Vec<Vec<String>> = body.iter().map(part).collect();
        let mut kinds = kinds;
        let columns = table.iter().map(Vec::len).max().unwrap_or(1);
        table.iter_mut().for_each(|row| row.resize(columns, String::new()));
        kinds.resize(columns, Align::Left);
        change(&mut table, &mut kinds, row, column);
        let new = if table.is_empty() || table[0].is_empty() { String::new() } else { tidy(&table, &kinds) };
        self.text.replace_range(whole.clone(), &new);
        self.go(whole.start + 2, false);
    }
}
