use super::inline::{Lift, Style};
use super::tint::Tint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Bold,
    Italic,
    Strike,
    Under,
    Mark,
    Color,
    Lift,
}

impl What {
    pub const ALL: [Self; 7] = [Self::Bold, Self::Italic, Self::Strike, Self::Under, Self::Mark, Self::Color, Self::Lift];

    pub fn turn_on(self, style: &mut Style) {
        match self {
            Self::Bold => style.bold = true,
            Self::Italic => style.italic = true,
            Self::Strike => style.strike = true,
            Self::Under => style.under = true,
            Self::Mark => (style.marked, style.glow) = (true, None),
            Self::Color | Self::Lift => {}
        }
    }

    pub fn same(self, one: &Style, two: &Style) -> bool {
        match self {
            Self::Bold => one.bold == two.bold,
            Self::Italic => one.italic == two.italic,
            Self::Strike => one.strike == two.strike,
            Self::Under => one.under == two.under,
            Self::Mark => (one.marked, one.glow) == (two.marked, two.glow),
            Self::Color => one.color == two.color,
            Self::Lift => one.lift == two.lift,
        }
    }

    pub fn signs(self, style: &Style) -> Option<(String, String)> {
        let pair = |open: &str, close: &str| Some((open.to_string(), close.to_string()));
        match self {
            Self::Bold if style.bold => pair("**", "**"),
            Self::Italic if style.italic => pair("*", "*"),
            Self::Strike if style.strike => pair("~~", "~~"),
            Self::Under if style.under => pair("<u>", "</u>"),
            Self::Mark if style.marked => match style.glow {
                Some(glow) => pair(&format!("<mark style=\"background: {glow}\">"), "</mark>"),
                None => pair("==", "=="),
            },
            Self::Color => pair(&format!("<span style=\"color: {}\">", style.color?), "</span>"),
            Self::Lift if style.lift == Lift::Up => pair("<sup>", "</sup>"),
            Self::Lift if style.lift == Lift::Down => pair("<sub>", "</sub>"),
            _ => None,
        }
    }
}

pub struct Open<'a> {
    pub name: &'a str,
    pub long: usize,
    pub what: What,
    pub style: Style,
}

pub fn open(text: &str, mut style: Style) -> Option<Open<'_>> {
    let rest = text.strip_prefix('<')?;
    let name = &rest[..rest.find(|letter: char| !letter.is_ascii_alphanumeric())?];
    let end = rest.find('>')?;
    let inner = &rest[name.len()..end];
    if !inner.is_empty() && !inner.starts_with(' ') || inner.ends_with('/') {
        return None;
    }
    let what = match name {
        "b" | "strong" => What::Bold,
        "i" | "em" => What::Italic,
        "s" | "del" | "strike" => What::Strike,
        "u" | "ins" => What::Under,
        "mark" => What::Mark,
        "sup" | "sub" => What::Lift,
        "span" | "font" => What::Color,
        _ => return None,
    };
    what.turn_on(&mut style);
    let css = |key: &str| {
        let pairs = value(inner, "style")?.split(';').filter_map(|pair| pair.split_once(':'));
        pairs.filter(|(name, _)| name.trim() == key).find_map(|(_, color)| Tint::read(color))
    };
    let back = || css("background").or_else(|| css("background-color"));
    match name {
        "sup" => style.lift = Lift::Up,
        "sub" => style.lift = Lift::Down,
        "mark" => style.glow = back(),
        "span" | "font" => {
            let (color, glow) = (css("color").or_else(|| Tint::read(value(inner, "color")?)), back());
            if color.is_none() && glow.is_none() {
                return None;
            }
            style.color = color.or(style.color);
            if glow.is_some() {
                (style.marked, style.glow) = (true, glow);
            }
            let what = if color.is_some() { What::Color } else { What::Mark };
            return Some(Open { name, long: end + 2, what, style });
        }
        _ => {}
    }
    Some(Open { name, long: end + 2, what, style })
}

pub fn value<'a>(inner: &'a str, name: &str) -> Option<&'a str> {
    let at = inner.match_indices(name).map(|(at, _)| at).find(|at| {
        let before = inner[..*at].chars().next_back();
        before.is_none_or(char::is_whitespace) && inner[at + name.len()..].trim_start().starts_with('=')
    })?;
    let rest = inner[at + name.len()..].trim_start()[1..].trim_start();
    let quote = rest.chars().next().filter(|letter| matches!(letter, '"' | '\''));
    match quote {
        Some(quote) => rest[1..].split_once(quote).map(|(value, _)| value),
        None => rest.split_whitespace().next(),
    }
}

pub fn close(inner: &str, name: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, _) in inner.match_indices('<') {
        let rest = &inner[at + 1..];
        if rest.strip_prefix('/').and_then(|rest| rest.strip_prefix(name)).is_some_and(|rest| rest.starts_with('>')) {
            if depth == 0 {
                return Some(at);
            }
            depth -= 1;
        } else if rest.strip_prefix(name).is_some_and(|rest| rest.starts_with(['>', ' '])) {
            depth += 1;
        }
    }
    None
}
