use std::ops::Range;
use vibenote_core::markdown::{Block, Target, cells, lines, pieces};

pub const GAP: char = '\u{1}';

#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub start: usize,
    pub text: String,
}

pub fn strips(text: &str) -> Vec<Strip> {
    let mut out = Vec::new();
    for line in lines(text) {
        match line.block {
            Block::Fence { .. } | Block::Code | Block::MathFence | Block::Math | Block::Rule => {}
            Block::TableRule | Block::TableLook | Block::Embed | Block::Front => {}
            Block::Open(_) | Block::Close | Block::Gap | Block::Contents => {}
            Block::TableHead | Block::TableRow => {
                for cell in cells(&text[line.range.clone()]) {
                    let range = line.range.start + cell.start..line.range.start + cell.end;
                    if !text[range.clone()].trim_start().starts_with('=') {
                        out.extend(strip(text, range));
                    }
                }
            }
            _ => out.extend(strip(text, line.content.min(line.range.end)..line.range.end)),
        }
    }
    out
}

fn strip(text: &str, range: Range<usize>) -> Option<Strip> {
    let own = &text[range.clone()];
    own.contains(char::is_alphabetic).then(|| Strip { start: range.start, text: bare(own) })
}

fn blank(bytes: &mut [u8], range: Range<usize>) {
    bytes[range].fill(GAP as u8);
}

fn bare(text: &str) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for piece in pieces(text) {
        let own = &text[piece.range.clone()];
        let reads = match &piece.target {
            None => true,
            Some(Target::Url(address)) => !address.contains(own.trim_end_matches('/')),
            Some(_) => false,
        };
        if piece.mark || piece.style.code || !reads {
            blank(&mut bytes, piece.range);
        }
    }
    for (start, _) in text.match_indices('<') {
        let rest = &text[start + 1..];
        if rest.starts_with(|letter: char| letter.is_ascii_alphabetic() || matches!(letter, '/' | '!'))
            && let Some(end) = rest.find('>')
        {
            blank(&mut bytes, start..start + end + 2);
        }
    }
    let left = String::from_utf8(bytes).unwrap_or_default();
    let mut bytes = left.as_bytes().to_vec();
    let mut at = 0;
    for part in left.split(|letter: char| letter.is_whitespace() || letter == GAP) {
        if is_odd(part) {
            blank(&mut bytes, at..at + part.len());
        }
        at += part.len();
        at += left[at..].chars().next().map_or(0, char::len_utf8);
    }
    String::from_utf8(bytes).unwrap_or_default()
}

fn is_odd(part: &str) -> bool {
    if part.contains(['@', '\\', '=', '^', '{', '}', '|', '~']) || part.contains("://") || part.starts_with("www.") {
        return true;
    }
    let core = part.trim_matches(|letter: char| !letter.is_alphanumeric());
    core.rsplit_once('.').is_some_and(|(front, end)| {
        let ending = (2..=5).contains(&end.len()) && end.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit());
        ending && front.chars().count() > 2
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(text: &str) -> Vec<String> {
        strips(text).into_iter().map(|strip| strip.text.split(GAP).filter(|part| !part.trim().is_empty()).collect::<Vec<_>>().join("|")).collect()
    }

    #[test]
    fn reads_only_prose() {
        assert_eq!(seen("---\ntags: x\n---\n# Titel\n```\ncode\n```\n$$\nx\n$$\nEnde"), ["Titel", "Ende"]);
        assert_eq!(seen("Ein `code` und $x$ mit [[Seite]] #tag"), ["Ein | und | mit "]);
        assert_eq!(seen("| Wort | =A1 |\n|---|---|\n| zwei | 3 |\n<!-- sheet {} -->"), ["Wort", "zwei"]);
        assert_eq!(seen("<u>unten</u> und **fett**"), ["unten| und |fett"]);
        assert_eq!(seen("Auf [diese Seite](https://a.de) oder https://b.de"), ["Auf |diese Seite| oder "]);
        assert_eq!(seen("Datei bild.png an a@b.de mit 1+2x=3"), ["Datei | an | mit "]);
        assert_eq!(seen("==Gelb markiert== hier"), ["Gelb markiert| hier"]);
    }

    #[test]
    fn keeps_every_place() {
        let text = "- [ ] **Üben** ä `ö` ende";
        let strip = &strips(text)[0];
        assert_eq!(strip.start + strip.text.len(), text.len());
        assert!(strip.text.ends_with(" ende"));
    }
}
