use super::wrap::{self, Wrap};
use std::ops::Range;

pub const TABLE_LOOK: &str = "<!-- sheet";

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Text,
    Heading(u8),
    Bullet { depth: u8 },
    Number { depth: u8, number: u32 },
    Task { depth: u8, state: char },
    Quote { depth: u8 },
    Callout { kind: String, shut: Option<bool> },
    Fence { language: String },
    Code,
    MathFence,
    Math,
    Rule,
    TableHead,
    TableRule,
    TableRow,
    TableLook,
    Embed,
    Front,
    Contents,
    Note,
    Open(Wrap),
    Close,
    Gap,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub range: Range<usize>,
    pub content: usize,
    pub block: Block,
    pub group: usize,
    pub callout: Option<String>,
}

impl Line {
    pub fn hidden(&self) -> bool {
        matches!(self.block, Block::Open(_) | Block::Close | Block::Gap)
    }

    pub fn grouped(&self) -> bool {
        matches!(
            self.block,
            Block::Fence { .. }
                | Block::Code
                | Block::MathFence
                | Block::Math
                | Block::TableHead
                | Block::TableRule
                | Block::TableRow
                | Block::TableLook
                | Block::Front
        )
    }
}

pub fn lines(text: &str) -> Vec<Line> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for part in text.split('\n') {
        ranges.push(start..start + part.len());
        start += part.len() + 1;
    }
    let mut out: Vec<Line> = Vec::with_capacity(ranges.len());
    let mut open: Option<(Open, usize)> = None;
    let mut callout: Option<String> = None;
    for (index, range) in ranges.iter().cloned().enumerate() {
        let line = &text[range.clone()];
        let trimmed = line.trim();
        let mut push = |block, content: usize, group: usize, callout: Option<String>| {
            out.push(Line { content: range.start + content, range: range.clone(), block, group, callout });
        };
        if let Some((kind, group)) = &open {
            let group = *group;
            match kind {
                Open::Fence(mark) if trimmed.starts_with(mark.as_str()) && trimmed.trim_start_matches(&mark[..1]).is_empty() => {
                    push(Block::Fence { language: String::new() }, 0, group, None);
                    open = None;
                }
                Open::Fence(_) => push(Block::Code, 0, group, None),
                Open::Math if trimmed.ends_with("$$") => {
                    push(Block::MathFence, 0, group, None);
                    open = None;
                }
                Open::Math => push(Block::Math, 0, group, None),
                Open::Note => {
                    push(Block::Note, 0, group, None);
                    if trimmed.ends_with("%%") {
                        open = None;
                    }
                }
                Open::Front => {
                    push(Block::Front, 0, group, None);
                    if trimmed == "---" {
                        open = None;
                    }
                }
                Open::Table if trimmed.starts_with(TABLE_LOOK) && trimmed.ends_with("-->") => {
                    push(Block::TableLook, 0, group, None);
                    open = None;
                }
                Open::Table if line.contains('|') => push(Block::TableRow, 0, group, None),
                Open::Table => open = None,
            }
            if open.is_some() || !matches!(out.last(), Some(last) if last.range.start != range.start) {
                continue;
            }
        }
        if index == 0 && trimmed == "---" && ranges[1..].iter().any(|next| text[next.clone()].trim() == "---") {
            open = Some((Open::Front, index));
            out.push(Line { content: range.start, range, block: Block::Front, group: index, callout: None });
            continue;
        }
        let mark: String = trimmed.chars().take_while(|letter| *letter == '`').collect();
        if mark.len() >= 3 && !trimmed[mark.len()..].contains('`') {
            let language = trimmed[mark.len()..].trim().to_string();
            open = Some((Open::Fence(mark), index));
            out.push(Line { content: range.start, range, block: Block::Fence { language }, group: index, callout: None });
            continue;
        }
        if trimmed == "$$" || (trimmed.starts_with("$$") && !trimmed[2..].contains("$$")) {
            open = Some((Open::Math, index));
            out.push(Line { content: range.start, range, block: Block::MathFence, group: index, callout: None });
            continue;
        }
        let closes = || ranges[index + 1..].iter().any(|next| text[next.clone()].trim_end().ends_with("%%"));
        if trimmed.starts_with("%%") && trimmed.matches("%%").count() == 1 && closes() {
            open = Some((Open::Note, index));
            out.push(Line { content: range.start, range, block: Block::Note, group: index, callout: None });
            continue;
        }
        let next = ranges.get(index + 1).map(|next| &text[next.clone()]);
        if line.contains('|') && next.is_some_and(is_table_rule) {
            open = Some((Open::Table, index));
            out.push(Line { content: range.start, range, block: Block::TableHead, group: index, callout: None });
            continue;
        }
        let (block, content) = single(line);
        callout = match (&block, callout) {
            (Block::Callout { kind, .. }, _) => Some(kind.clone()),
            (Block::Quote { .. }, running) => running,
            _ => None,
        };
        out.push(Line { content: range.start + content, range, block, group: index, callout: callout.clone() });
    }
    for index in 1..out.len() {
        if is_table_rule(&text[out[index].range.clone()]) && out[index - 1].block == Block::TableHead {
            out[index].block = Block::TableRule;
        }
    }
    if text.contains(wrap::CLOSE) {
        wrap::mark(text, &mut out);
    }
    out
}

enum Open {
    Fence(String),
    Math,
    Front,
    Table,
    Note,
}

fn single(line: &str) -> (Block, usize) {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    let depth = (line[..indent].chars().map(|letter| if letter == '\t' { 4 } else { 1 }).sum::<usize>() / 2).min(8) as u8;
    let depth = if line.starts_with('\t') { line.chars().take_while(|letter| *letter == '\t').count().min(8) as u8 } else { depth };
    let level = trimmed.bytes().take_while(|byte| *byte == b'#').count();
    if indent == 0 && (1..=6).contains(&level) && trimmed[level..].starts_with(' ') {
        return (Block::Heading(level as u8), level + 1);
    }
    let bare: String = trimmed.chars().filter(|letter| !letter.is_whitespace()).collect();
    if bare.len() >= 3 && ["-", "*", "_"].iter().any(|mark| bare.trim_matches(mark.chars().next().unwrap_or('-')).is_empty()) {
        return (Block::Rule, 0);
    }
    if trimmed.starts_with('>') {
        return quote(line, indent);
    }
    if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|mark| trimmed.strip_prefix(mark)) {
        let mut letters = rest.chars();
        if let (Some('['), Some(state), Some(']')) = (letters.next(), letters.next(), letters.next())
            && letters.next().is_none_or(|letter| letter == ' ')
        {
            let content = indent + 2 + 2 + state.len_utf8() + 1;
            return (Block::Task { depth, state }, content.min(line.len()));
        }
        return (Block::Bullet { depth }, indent + 2);
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits) && (trimmed[digits..].starts_with(". ") || trimmed[digits..].starts_with(") ")) {
        return (Block::Number { depth, number: trimmed[..digits].parse().unwrap_or(1) }, indent + digits + 2);
    }
    let alone = trimmed.trim_end();
    if alone.eq_ignore_ascii_case("[toc]") {
        return (Block::Contents, 0);
    }
    let wiki = alone.starts_with("![[") && alone.ends_with("]]") && alone.matches("]]").count() == 1;
    let image = alone.starts_with("![") && alone.ends_with(')') && alone.matches("](").count() == 1;
    let math = alone.len() > 4 && alone.starts_with("$$") && alone.ends_with("$$");
    if wiki || image || math {
        return (Block::Embed, 0);
    }
    (Block::Text, 0)
}

fn quote(line: &str, indent: usize) -> (Block, usize) {
    let mut place = indent;
    let mut depth = 0;
    while line[place..].starts_with('>') {
        depth += 1;
        place += 1;
        if line[place..].starts_with(' ') {
            place += 1;
        }
    }
    if let Some(rest) = line[place..].strip_prefix("[!")
        && let Some(end) = rest.find(']')
    {
        let kind = rest[..end].to_lowercase();
        let after = place + 2 + end + 1;
        let shut = line[after..].starts_with(['-', '+']).then(|| line[after..].starts_with('-'));
        let after = after + shut.is_some() as usize;
        let content = after + line[after..].starts_with(' ') as usize;
        return (Block::Callout { kind, shut }, content);
    }
    (Block::Quote { depth }, place)
}

fn is_table_rule(line: &str) -> bool {
    let line = line.trim();
    line.contains('-') && line.contains('|') && line.chars().all(|letter| matches!(letter, '|' | '-' | ':' | ' '))
}
