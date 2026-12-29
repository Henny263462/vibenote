use crate::names::decoded;
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub under: bool,
    pub marked: bool,
    pub code: bool,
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
    pub target: Option<Target>,
}

pub fn pieces(text: &str) -> Vec<Piece> {
    let mut reader = Reader { text, out: Vec::new() };
    reader.read(0..text.len(), Style::default(), None);
    reader.out
}

struct Reader<'a> {
    text: &'a str,
    out: Vec<Piece>,
}

const PAIRS: &[&str] = &["**", "__", "~~", "==", "++", "*", "_"];

impl Reader<'_> {
    fn push(&mut self, range: Range<usize>, style: Style, mark: bool, target: Option<Target>) {
        if range.is_empty() {
            return;
        }
        if let Some(last) = self.out.last_mut()
            && last.range.end == range.start
            && last.style == style
            && last.mark == mark
            && last.target == target
            && !matches!(target, Some(Target::Math(_) | Target::Embed(_)))
        {
            last.range.end = range.end;
            return;
        }
        self.out.push(Piece { range, style, mark, target });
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
        match *mark {
            "**" | "__" => inside.bold = true,
            "~~" => inside.strike = true,
            "==" => inside.marked = true,
            "++" => inside.under = true,
            _ => inside.italic = true,
        }
        let (start, end) = (at + mark.len(), at + mark.len() + length);
        self.push(at..start, style, true, target.clone());
        self.read(start..end, inside, target.clone());
        self.push(end..end + mark.len(), style, true, target.clone());
        Some(end + mark.len())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(text: &str) -> String {
        pieces(text).iter().filter(|piece| !piece.mark).map(|piece| &text[piece.range.clone()]).collect()
    }

    fn style(text: &str, word: &str) -> Style {
        pieces(text).into_iter().find(|piece| &text[piece.range.clone()] == word).unwrap().style
    }

    fn target(text: &str) -> Option<Target> {
        pieces(text).into_iter().find_map(|piece| piece.target)
    }

    #[test]
    fn hides_marks_and_keeps_text() {
        assert_eq!(seen("**fett** und *schräg* ~~weg~~ ==hell== ++unten++ `code`"), "fett und schräg weg hell unten code");
        assert_eq!(seen(r"\*kein\* Stern"), "*kein* Stern");
        assert_eq!(seen("2 * 3 * 4 und a_b_c"), "2 * 3 * 4 und a_b_c");
        assert_eq!(seen("**offen und *halb"), "**offen und *halb");
    }

    #[test]
    fn nests_styles() {
        let style = style("**a *b* c**", "b");
        assert!(style.bold && style.italic);
        assert_eq!(seen("***x***"), "x");
    }

    #[test]
    fn finds_targets() {
        assert_eq!(target("siehe [[Uni/Mathe|dort]]"), Some(Target::Page("Uni/Mathe".into())));
        assert_eq!(seen("siehe [[Uni/Mathe|dort]]"), "siehe dort");
        assert_eq!(target("[netz](https://a.de/b)"), Some(Target::Url("https://a.de/b".into())));
        assert_eq!(target("(https://a.de/b)."), Some(Target::Url("https://a.de/b".into())));
        assert_eq!(target("ein #tag/unter, ja"), Some(Target::Tag("tag/unter".into())));
        assert_eq!(target("Farbe #123 und a#b"), None);
        assert_eq!(target("Es gilt $x^2$."), Some(Target::Math("x^2".into())));
        assert_eq!(target("Kostet 5$ oder 6$"), None);
        assert_eq!(target("![[bild.png|300]]"), Some(Target::Embed("bild.png".into())));
        assert_eq!(target("wahr[^1]"), Some(Target::Note("1".into())));
    }

    #[test]
    fn covers_every_byte_in_order() {
        let samples = ["**ä** [[ö|ü]] `", "![x](y) $$a$$ *", "[a](b", "]]]][[[[", "****", "====", "`` ` ``", "#", "[^]", "_*_*_", "https://", "\\"];
        for text in samples {
            let mut at = 0;
            for piece in pieces(text) {
                assert_eq!(piece.range.start, at, "{text}");
                at = piece.range.end;
            }
            assert_eq!(at, text.len(), "{text}");
        }
    }
}
