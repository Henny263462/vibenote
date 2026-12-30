use super::tag::Tag;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub main: String,
    pub boxes: Vec<(Tag, String)>,
}

#[derive(Default)]
struct Walk {
    fence: Option<String>,
    depth: i32,
}

impl Walk {
    fn step(&mut self, line: &str) {
        let trimmed = line.trim();
        let mark: String = trimmed.chars().take_while(|letter| *letter == '`').collect();
        match &self.fence {
            Some(open) if trimmed.starts_with(open.as_str()) && trimmed.trim_start_matches('`').is_empty() => self.fence = None,
            Some(_) => {}
            None if mark.len() >= 3 && !trimmed[mark.len()..].contains('`') => self.fence = Some(mark),
            None if line.starts_with("</div") => self.depth -= 1,
            None if line.starts_with("<div") && !line.contains("</div") => self.depth += 1,
            None => {}
        }
    }
}

pub fn read(text: &str) -> Doc {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let twice = |lines: &[&str], at: usize| {
        let next = lines.get(at + 1).filter(|next| lines[at].starts_with("<div") && next.starts_with("<div"))?;
        Tag::read(lines[at]).zip(Tag::read(next)).filter(|(one, two)| !one.id.is_empty() && one.id == two.id)
    };
    let (mut doc, mut walk, mut open, mut at) = (Doc::default(), Walk::default(), 0, 0);
    while at < lines.len() {
        while walk.fence.is_none() && twice(&lines, at).is_some() {
            lines.remove(at);
        }
        let found = walk.fence.is_none().then(|| Tag::read(lines[at])).flatten().zip(end(&lines, at));
        let Some((tag, last)) = found else {
            walk.step(lines[at]);
            at += 1;
            continue;
        };
        doc.add(&lines[open..at], true);
        let mut inner = &lines[at + 1..last];
        if inner.first().is_some_and(|line| line.trim().is_empty()) {
            inner = &inner[1..];
        }
        if inner.last().is_some_and(|line| line.trim().is_empty()) {
            inner = &inner[..inner.len() - 1];
        }
        doc.boxes.push((tag, inner.join("\n")));
        at = last + 1;
        open = at;
    }
    doc.add(&lines[open.min(lines.len())..], false);
    doc.name();
    doc
}

fn end(lines: &[&str], from: usize) -> Option<usize> {
    let mut walk = Walk::default();
    (from..lines.len()).find(|index| {
        walk.step(lines[*index]);
        walk.depth == 0 && *index > from
    })
}

impl Doc {
    fn add(&mut self, lines: &[&str], more: bool) {
        if self.boxes.is_empty() {
            let lines = if more && lines.last().is_some_and(|line| line.is_empty()) { &lines[..lines.len() - 1] } else { lines };
            self.main = lines.join("\n");
            return;
        }
        let text = lines.join("\n");
        let text = text.trim_matches('\n');
        if !text.trim().is_empty() {
            if !self.main.is_empty() {
                self.main.push_str("\n\n");
            }
            self.main.push_str(text);
        }
    }

    fn name(&mut self) {
        let number = |id: &str| id.strip_prefix('b').and_then(|number| number.parse::<u32>().ok());
        let mut last = self.boxes.iter().filter_map(|(tag, _)| number(&tag.id)).max().unwrap_or(0);
        let mut seen = std::collections::HashSet::from([String::new(), super::MAIN.into()]);
        for (tag, _) in &mut self.boxes {
            if !seen.insert(tag.id.clone()) {
                last += 1;
                tag.id = format!("b{last}");
                seen.insert(tag.id.clone());
            }
        }
    }

    pub fn write(&self) -> String {
        if self.boxes.is_empty() {
            return shield(&self.main, |line| Tag::read(line).is_some());
        }
        let mut out = closed(&self.main, |line| Tag::read(line).is_some());
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        for (index, (tag, text)) in self.boxes.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            let mut walk = Walk::default();
            let even = text.split('\n').all(|line| {
                walk.step(line);
                walk.depth >= 0
            });
            let safe = even && walk.depth == 0;
            let text = closed(text, |line| !safe && (line.starts_with("</div") || line.starts_with("<div")));
            out.push_str(&format!("{}\n\n{text}\n\n</div>\n", tag.write()));
        }
        out
    }
}

fn closed(text: &str, risky: impl Fn(&str) -> bool) -> String {
    let mut out = shield(text, risky);
    let mut walk = Walk::default();
    out.split('\n').for_each(|line| walk.step(line));
    if let Some(fence) = walk.fence {
        out.push('\n');
        out.push_str(&fence);
    }
    out
}

fn shield(text: &str, risky: impl Fn(&str) -> bool) -> String {
    let mut walk = Walk::default();
    let lines = text.split('\n').map(|line| {
        let risk = walk.fence.is_none() && risky(line);
        walk.step(line);
        if risk { format!(" {line}") } else { line.to_string() }
    });
    lines.collect::<Vec<_>>().join("\n")
}
