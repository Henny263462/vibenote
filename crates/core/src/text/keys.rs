use super::{Buffer, spots};
use crate::calc::Spot;
use crate::markdown::{Block, Line, cells, lines};
use crate::sheet::{Grid, Table};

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
        let split = self.leave_tags();
        let line = self.current();
        let text = self.text[line.range.clone()].to_string();
        let empty = line.content == line.range.end;
        if empty && !plain && self.end_wrap() {
            return;
        }
        if line.callout.is_some() && !plain && !matches!(line.block, Block::Callout { .. }) && self.enter_within(&line) {
            return;
        }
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
            Block::TableHead | Block::TableRow if self.is_sheet() => return self.next_row(),
            Block::TableHead | Block::TableRow => return self.new_row(&line),
            _ => String::new(),
        };
        let list = matches!(line.block, Block::Bullet { .. } | Block::Task { .. } | Block::Number { .. } | Block::Quote { .. });
        if empty && list && !plain && self.unwrap_prefix() {
            return;
        }
        self.insert(&format!("\n{prefix}"));
        self.renumber();
        if split {
            self.go(self.over(self.head, true), false);
        }
    }

    fn enter_within(&mut self, line: &Line) -> bool {
        let inner = self.within(line);
        let own = &self.text[line.content..line.range.end];
        let front = &own[..own.len() - own.trim_start().len()];
        let mark = match inner.block {
            Block::Bullet { .. } => own[..inner.content].to_string(),
            Block::Task { .. } => format!("{front}{} [ ] ", &own[front.len()..front.len() + 1]),
            Block::Number { number, .. } => format!("{front}{}{}", number + 1, &own[inner.content - 2..inner.content]),
            _ => return false,
        };
        if inner.content == inner.range.end {
            self.replace(line.content..line.range.end, "");
        } else {
            let quote = self.text[line.range.start..line.content].to_string();
            self.insert(&format!("\n{quote}{mark}"));
        }
        true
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
                if self.is_sheet() {
                    self.table(|grid, spot| {
                        grid.add_row(spot.row + 1);
                        Spot { row: spot.row + 1, column: 0 }
                    });
                } else if let Some(last) = last {
                    self.go(last.range.end, false);
                    self.new_row(&last);
                }
            }
            None => {}
        }
    }

    pub fn is_sheet(&self) -> bool {
        Table::at(&self.text, self.head).is_some_and(|table| table.grid.look.is_some())
    }

    fn next_row(&mut self) {
        self.table(|grid, spot| {
            if spot.row + 1 == grid.rows.len() {
                grid.add_row(spot.row + 1);
            }
            Spot { row: spot.row + 1, ..spot }
        });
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

    pub fn table(&mut self, change: impl FnOnce(&mut Grid, Spot) -> Spot) {
        let Some(mut table) = Table::at(&self.text, self.head) else { return };
        let Some(spot) = table.spot(self.head) else { return };
        let spot = change(&mut table.grid, spot);
        let start = table.range.start;
        self.text.replace_range(table.range, &table.grid.write());
        let new = Table::at(&self.text, start);
        let cell = new.and_then(|table| table.cells.get(spot.row.min(table.cells.len() - 1))?.get(spot.column).cloned());
        let at = cell.map_or(self.near(start.min(self.text.len())), |cell| cell.end);
        self.go(at, false);
    }
}
