use std::cmp::Ordering;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;
use vibenote_lang::t;

const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const DEVICES: &[&str] = &["con", "prn", "aux", "nul"];
const LONGEST: usize = 100;

pub fn clean(name: &str) -> String {
    let swapped: String = name.nfc().map(|letter| if FORBIDDEN.contains(&letter) || letter.is_control() { ' ' } else { letter }).collect();
    let words: Vec<&str> = swapped.split_whitespace().collect();
    let joined = words.join(" ");
    let short: String = joined.trim_start_matches('.').chars().take(LONGEST).collect();
    let name = short.trim_matches([' ', '.']).to_string();
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    let numbered = (stem.starts_with("com") || stem.starts_with("lpt")) && stem.len() == 4 && stem.ends_with(|letter: char| letter.is_ascii_digit());
    if name.is_empty() {
        t("Untitled").into()
    } else if DEVICES.contains(&stem.as_str()) || numbered {
        format!("{name}_")
    } else {
        name
    }
}

pub fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

pub fn free(folder: &Path, stem: &str, ending: &str) -> String {
    let named = |number: usize| if number < 2 { format!("{stem}{ending}") } else { format!("{stem} {number}{ending}") };
    (1..).map(named).find(|name| !folder.join(name).exists()).unwrap_or_default()
}

pub fn slug(text: &str) -> String {
    let plain: String = text.nfc().flat_map(char::to_lowercase).map(|letter| if letter.is_alphanumeric() { letter } else { ' ' }).collect();
    let words: Vec<&str> = plain.split_whitespace().take(6).collect();
    let joined: String = words.join("-").chars().take(48).collect();
    if joined.is_empty() { "text".into() } else { clean(joined.trim_matches('-')) }
}

pub fn decoded(text: &str) -> String {
    if !text.contains('%') {
        return text.into();
    }
    let (bytes, mut out, mut at) = (text.as_bytes(), Vec::with_capacity(text.len()), 0);
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| text.get(at + 1..at + 3)).flatten().and_then(|code| u8::from_str_radix(code, 16).ok());
        out.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| text.into())
}

pub fn natural(left: &str, right: &str) -> Ordering {
    let (mut a, mut b) = (left.chars().peekable(), right.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return left.cmp(right),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let order = number(&mut a).cmp(&number(&mut b));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

fn number(letters: &mut std::iter::Peekable<std::str::Chars>) -> u128 {
    let mut value = 0u128;
    while let Some(digit) = letters.peek().and_then(|letter| letter.to_digit(10)) {
        value = value.saturating_mul(10).saturating_add(digit as u128);
        letters.next();
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_names_for_windows() {
        assert_eq!(clean("  Mathe: Teil 1/2?  "), "Mathe Teil 1 2");
        assert_eq!(clean("CON"), "CON_");
        assert_eq!(clean("com1.txt"), "com1.txt_");
        assert_eq!(clean("...."), t("Untitled"));
        assert_eq!(clean(".geheim"), "geheim");
        assert_eq!(clean("Übung ä"), "Übung ä");
    }

    #[test]
    fn sorts_like_people_do() {
        let mut names = vec!["Seite 10", "seite 2", "Seite 1", "Anfang"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["Anfang", "Seite 1", "seite 2", "Seite 10"]);
    }

    #[test]
    fn finds_free_names() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Neu.md"), "").unwrap();
        assert_eq!(free(folder.path(), "Neu", ".md"), "Neu 2.md");
        assert_eq!(free(folder.path(), "Alt", ".md"), "Alt.md");
    }

    #[test]
    fn decodes_web_names() {
        assert_eq!(decoded("Mein%20Bild%C3%BC.png"), "Mein Bildü.png");
        assert_eq!(decoded("100% %ä %"), "100% %ä %");
    }

    #[test]
    fn makes_file_names_from_text() {
        assert_eq!(slug("## Die Kettenregel, kurz!"), "die-kettenregel-kurz");
        assert_eq!(slug("***"), "text");
    }
}
