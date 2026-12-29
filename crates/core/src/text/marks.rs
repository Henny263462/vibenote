use super::Buffer;

impl Buffer {
    pub fn toggle(&mut self, mark: &str) {
        let line = self.line(self.head);
        if self.is_empty() {
            if self.leave(mark) {
                return;
            }
            let word = self.word_at(self.head);
            let solid = !self.text[word.clone()].trim().is_empty() && self.text[word.clone()].chars().any(char::is_alphanumeric);
            if solid && word.start < self.head {
                let head = self.head;
                self.select(word);
                self.toggle(mark);
                let moved = if self.range().start > line.start && self.text[..self.range().start].ends_with(mark) { head + mark.len() } else { head };
                return self.go(moved.min(self.range().end), false);
            }
            self.insert(&format!("{mark}{mark}"));
            let inside = self.head - mark.len();
            (self.anchor, self.head) = (inside, inside);
            return;
        }
        if self.selected().contains('\n') {
            return self.toggle_rows(mark);
        }
        let mut range = self.range();
        let chosen = &self.text[range.clone()];
        let front = chosen.len() - chosen.trim_start().len();
        let back = chosen.trim_end().len();
        if front >= back {
            return;
        }
        range = range.start + front..range.start + back;
        let long = mark.len();
        let chosen = self.text[range.clone()].to_string();
        let outside = self.text[..range.start].ends_with(mark) && self.text[range.end..].starts_with(mark) && !self.is_other(mark, range.start);
        if outside {
            self.text.replace_range(range.end..range.end + long, "");
            self.text.replace_range(range.start - long..range.start, "");
            self.select(range.start - long..range.end - long);
        } else if chosen.len() > long * 2 && chosen.starts_with(mark) && chosen.ends_with(mark) && !(mark == "*" && chosen.starts_with("**")) {
            let inner = chosen[long..chosen.len() - long].to_string();
            self.text.replace_range(range.clone(), &inner);
            self.select(range.start..range.start + inner.len());
        } else {
            self.text.replace_range(range.clone(), &format!("{mark}{chosen}{mark}"));
            self.select(range.start + long..range.end + long);
        }
    }

    fn leave(&mut self, mark: &str) -> bool {
        let (head, long) = (self.head, mark.len());
        let star = mark.starts_with('*');
        let run = |text: &mut dyn Iterator<Item = u8>| text.take_while(|byte| *byte == b'*').count();
        let after = run(&mut self.text[head..].bytes());
        let before = run(&mut self.text[..head].bytes().rev());
        let fits = |stars: usize| if long == 1 { stars % 2 == 1 } else { stars >= 2 };
        let closes = if star { fits(after) } else { self.text[head..].starts_with(mark) };
        let opens = if star { fits(before) } else { self.text[..head].ends_with(mark) };
        if closes && opens {
            self.text.replace_range(head - long..head + long, "");
            self.go(head - long, false);
            return true;
        }
        let glued = self.text[..head].chars().next_back().is_some_and(|letter| letter != '\n');
        let line = self.line(head);
        let open = self.text[line.start..head].matches(mark).count() % 2 == 1;
        if closes && glued && open {
            self.go(head + long, false);
            return true;
        }
        false
    }

    fn is_other(&self, mark: &str, at: usize) -> bool {
        let stars = self.text[..at].bytes().rev().take_while(|byte| *byte == b'*').count();
        mark == "*" && stars == 2
    }

    fn toggle_rows(&mut self, mark: &str) {
        let rows = self.touched();
        let long = mark.len();
        let wrapped = rows.iter().filter(|row| row.content < row.range.end).all(|row| {
            let text = &self.text[row.content..row.range.end];
            text.len() >= long * 2 && text.starts_with(mark) && text.ends_with(mark)
        });
        self.edit_lines(|line, text| {
            let (front, body) = text.split_at(line.content - line.range.start);
            match body.is_empty() {
                true => text.to_string(),
                false if wrapped => format!("{front}{}", &body[long..body.len() - long]),
                false => format!("{front}{mark}{body}{mark}"),
            }
        });
    }

    pub fn wrap(&mut self, front: &str, back: &str) {
        let range = self.range();
        let chosen = self.selected().to_string();
        self.replace(range.clone(), &format!("{front}{chosen}{back}"));
        self.select(range.start + front.len()..range.end + front.len());
    }

    pub fn clear_marks(&mut self) {
        let range = if self.is_empty() { self.current().content..self.current().range.end } else { self.range() };
        let chosen = &self.text[range.clone()];
        let plain: String = crate::markdown::pieces(chosen).iter().filter(|piece| !piece.mark).map(|piece| &chosen[piece.range.clone()]).collect();
        self.replace(range.clone(), &plain);
        self.select(range.start..range.start + plain.len());
    }
}
