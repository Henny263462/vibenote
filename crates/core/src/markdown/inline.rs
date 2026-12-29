use super::html::{self, What};
use super::tint::Tint;
use crate::names::decoded;
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lift {
    #[default]
    None,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub under: bool,
    pub marked: bool,
    pub code: bool,
    pub note: bool,
    pub color: Option<Tint>,
    pub glow: Option<Tint>,
    pub lift: Lift,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Page(String),
    Url(String),
    Tag(String),
    Math(String),
    Embed(String),
    Note(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub range: Range<usize>,
    pub style: Style,
    pub mark: bool,
    pub tag: bool,
    pub target: Option<Target>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub open: Range<usize>,
    pub close: Range<usize>,
    pub what: What,
    pub style: Style,
}

pub fn pieces(text: &str) -> Vec<Piece> {
    Reader::of(text).out
}

pub fn pairs(text: &str) -> Vec<Pair> {
    Reader::of(text).pairs
}

struct Reader<'a> {
    text: &'a str,
    out: Vec<Piece>,
    pairs: Vec<Pair>,
}

const PAIRS: &[&str] = &["**", "__", "~~", "==", "++", "*", "_"];

impl<'a> Reader<'a> {
    fn of(text: &'a str) -> Self {
        let mut reader = Self { text, out: Vec::new(), pairs: Vec::new() };
        reader.read(0..text.len(), Style::default(), None);
        reader
    }

    fn push(&mut self, range: Range<usize>, style: Style, mark: bool, target: Option<Target>) {
        if range.is_empty() {
            return;
        }
        if let Some(last) = self.out.last_mut()
            && last.range.end == range.start
            && last.style == style
            && last.mark == mark
            && !last.tag
            && last.target == target
            && !matches!(target, Some(Target::Math(_) | Target::Embed(_)))
        {
            last.range.end = range.end;
            return;
        }
        self.out.push(Piece { range, style, mark, tag: false, target });
    }

    fn read(&mut self, range: Range<usize>, style: Style, target: Option<Target>) {
        let mut at = range.start;
        while at < range.end {
            let rest = &self.text[at..range.end];
            let Some(letter) = rest.chars().next() else { break };
            let before = self.text[..at].chars().next_back();
            let next = match letter {
                '\\' if rest[1..].starts_with(|letter: char| letter.is_ascii_punctuation()) => {
                    self.push(at..at + 1, style, true, target.clone());
                    self.push(at + 1..at + 2, style, false, target.clone());
                    Some(at + 2)
                }
                '`' => self.code(at, rest, style),
                '$' if target.is_none() => self.math(at, rest, style),
                '!' if rest.starts_with("![[") => self.wiki(at, rest, style, true),
                '[' if rest.starts_with("[[") => self.wiki(at, rest, style, false),
                '[' if target.is_none() => self.link(at, rest, style),
                '!' if rest.starts_with("![") => self.link(at, rest, style),
                '*' | '_' | '~' | '=' | '+' => self.pair(at, rest, style, &target, before),
                '<' => self.html(at, rest, style, &target),
                '%' if rest.starts_with("%%") => self.note(at, rest, style),
                '#' if target.is_none() && before.is_none_or(|before| before.is_whitespace() || before == '(') => self.tag(at, rest, style),
                'h' if target.is_none() && before.is_none_or(|before| !before.is_alphanumeric()) => self.url(at, rest, style),
                _ => None,
            };
            at = next.unwrap_or_else(|| {
                let end = at + letter.len_utf8();
                self.push(at..end, style, false, target.clone());
                end
            });
        }
    }

    fn code(&mut self, at: usize, rest: &str, style: Style) -> Option<usize> {
        let ticks = rest.bytes().take_while(|byte| *byte == b'`').count();
        let mark = &rest[..ticks];
        let length = rest[ticks..].find(mark).filter(|length| *length > 0)?;
        let (start, end) = (at + ticks, at + ticks + length);
        self.push(at..start, style, true, None);
        self.push(start..end, Style { code: true, ..style }, false, None);
        self.push(end..end + ticks, style, true, None);
        Some(end + ticks)
    }

    fn math(&mut self, at: usize, rest: &str, style: Style) -> Option<usize> {
        let wide = rest.starts_with("$$") as usize + 1;
        let inner = &rest[wide..];
        let length = inner.find(&"$$"[..wide]).filter(|length| *length > 0)?;
        let formula = &inner[..length];
        let after = inner[length + wide..].chars().next();
        if formula.starts_with(' ') || formula.ends_with([' ', '\\']) || after.is_some_and(|letter| letter.is_ascii_digit()) {
            return None;
        }
        let end = at + wide * 2 + length;
        self.push(at..end, style, false, Some(Target::Math(formula.into())));
        Some(end)
    }

    fn wiki(&mut self, at: usize, rest: &str, style: Style, embed: bool) -> Option<usize> {
        let open = 2 + embed as usize;
        let length = rest[open..].find("]]").filter(|length| *length > 0)?;
        let inner = &rest[open..open + length];
        let (page, label) = inner.split_once('|').unwrap_or((inner, inner));
        let end = at + open + length;
        if embed {
            self.push(at..end + 2, style, false, Some(Target::Embed(page.trim().into())));
            return Some(end + 2);
        }
        self.push(at..end - label.len(), style, true, None);
        self.push(end - label.len()..end, style, false, Some(Target::Page(page.trim().into())));
        self.push(end..end + 2, style, true, None);
        Some(end + 2)
    }

    fn link(&mut self, at: usize, rest: &str, style: Style) -> Option<usize> {
        let open = 1 + rest.starts_with('!') as usize;
        let mut depth = 0;
        let close = rest[open..].char_indices().find_map(|(index, letter)| {
            depth += (letter == '[') as i32 - (letter == ']') as i32;
            (depth < 0).then_some(open + index)
        })?;
        let label = &rest[open..close];
        if let Some(note) = label.strip_prefix('^') {
            self.push(at..at + 2, style, true, None);
            self.push(at + 2..at + close, style, false, Some(Target::Note(note.into())));
            self.push(at + close..at + close + 1, style, true, None);
            return Some(at + close + 1);
        }
        let inner = rest[close + 1..].strip_prefix('(')?;
        let length = inner.find(')')?;
        let (address, end) = (inner[..length].trim(), at + close + 2 + length + 1);
        if open == 2 {
            self.push(at..end, style, false, Some(Target::Embed(address.into())));
            return Some(end);
        }
        let web = address.contains("://") || address.starts_with("mailto:");
        let target = if web { Target::Url(address.into()) } else { Target::Page(decoded(address)) };
        self.push(at..at + 1, style, true, None);
        self.read(at + 1..at + close, style, Some(target));
        self.push(at + close..end, style, true, None);
        Some(end)
    }

    fn pair(&mut self, at: usize, rest: &str, style: Style, target: &Option<Target>, before: Option<char>) -> Option<usize> {
        let mark = PAIRS.iter().find(|mark| rest.starts_with(**mark))?;
        let inner = &rest[mark.len()..];
        if inner.starts_with(|letter: char| letter.is_whitespace()) || (mark.starts_with('_') && before.is_some_and(char::is_alphanumeric)) {
            return None;
        }
        let single = mark.len() == 1;
        let length = inner.char_indices().map(|(index, _)| index).filter(|index| inner[*index..].starts_with(*mark)).find(|index| {
            let (head, tail) = (&inner[..*index], &inner[index + mark.len()..]);
            let closes = !head.is_empty() && !head.ends_with(|letter: char| letter.is_whitespace() || letter == '\\');
            let word = !mark.starts_with('_') || !tail.starts_with(char::is_alphanumeric);
            let alone = !single || (!tail.starts_with(*mark) && !head.ends_with(*mark));
            let whole = single || !tail.starts_with(&mark[..1]) || head.ends_with(&mark[..1]);
            closes && word && alone && whole
        })?;
        let mut inside = style;
        let what = match *mark {
            "**" | "__" => What::Bold,
            "~~" => What::Strike,
            "==" => What::Mark,
            "++" => What::Under,
            _ => What::Italic,
        };
        what.turn_on(&mut inside);
        let (start, end) = (at + mark.len(), at + mark.len() + length);
        self.pairs.push(Pair { open: at..start, close: end..end + mark.len(), what, style: inside });
        self.push(at..start, style, true, target.clone());
        self.read(start..end, inside, target.clone());
        self.push(end..end + mark.len(), style, true, target.clone());
        Some(end + mark.len())
    }

    fn html(&mut self, at: usize, rest: &str, style: Style, target: &Option<Target>) -> Option<usize> {
        let found = html::open(rest, style)?;
        let (start, end) = (at + found.long, at + found.long + html::close(&rest[found.long..], found.name)?);
        let last = end + found.name.len() + 3;
        self.pairs.push(Pair { open: at..start, close: end..last, what: found.what, style: found.style });
        self.out.push(Piece { range: at..start, style, mark: true, tag: true, target: target.clone() });
        self.read(start..end, found.style, target.clone());
        self.out.push(Piece { range: end..last, style, mark: true, tag: true, target: target.clone() });
        Some(last)
    }

    fn note(&mut self, at: usize, rest: &str, style: Style) -> Option<usize> {
        let length = rest[2..].find("%%").filter(|length| *length > 0)?;
        let (start, end) = (at + 2, at + 2 + length);
        self.push(at..start, style, true, None);
        self.read(start..end, Style { note: true, ..style }, None);
        self.push(end..end + 2, style, true, None);
        Some(end + 2)
    }

    fn tag(&mut self, at: usize, rest: &str, style: Style) -> Option<usize> {
        let name: String = rest[1..].chars().take_while(|letter| letter.is_alphanumeric() || matches!(letter, '-' | '_' | '/')).collect();
        if name.is_empty() || name.chars().all(|letter| letter.is_ascii_digit()) {
            return None;
        }
        let end = at + 1 + name.len();
        self.push(at..end, style, false, Some(Target::Tag(name)));
        Some(end)
    }

    fn url(&mut self, at: usize, rest: &str, style: Style) -> Option<usize> {
        if !rest.starts_with("https://") && !rest.starts_with("http://") {
            return None;
        }
        let long = rest.find(|letter: char| letter.is_whitespace() || matches!(letter, '<' | '>' | '"')).unwrap_or(rest.len());
        let mut address = rest[..long].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '_']);
        if address.ends_with(')') && !address.contains('(') {
            address = address.trim_end_matches(')');
        }
        if address.len() <= "https://".len() {
            return None;
        }
        self.push(at..at + address.len(), style, false, Some(Target::Url(address.into())));
        Some(at + address.len())
    }
}
