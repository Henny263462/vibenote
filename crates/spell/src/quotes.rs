use crate::short;
use vibenote_core::markdown::{Block, Target, lines, pieces};

fn pair(language: &str) -> (&'static str, &'static str) {
    match short(language) {
        "de" if language.ends_with("CH") => ("«", "»"),
        "de" | "cs" | "sk" | "sl" | "bg" | "is" | "lt" => ("„", "“"),
        "pl" | "ro" | "hu" | "hr" => ("„", "”"),
        "fr" => ("«\u{a0}", "\u{a0}»"),
        "es" | "it" | "ru" | "uk" | "el" | "nb" | "nn" | "no" => ("«", "»"),
        "sv" | "fi" => ("”", "”"),
        "da" => ("»", "«"),
        _ => ("“", "”"),
    }
}

pub fn typed(text: &str, at: usize, language: &str) -> Option<&'static str> {
    let mark = text[at..].chars().next()?;
    let line = lines(text).into_iter().find(|line| line.range.start <= at && at < line.range.end)?;
    let skips = match line.block {
        Block::Fence { .. } | Block::Code | Block::MathFence | Block::Math | Block::Front | Block::TableLook | Block::Embed => true,
        Block::TableRow | Block::TableHead => {
            let front = &text[line.range.start..at];
            front.rsplit('|').next().is_some_and(|cell| cell.trim_start().starts_with('='))
        }
        _ => false,
    };
    let start = line.range.start;
    let front = &text[start..at];
    let open = |mark: char| front.matches(mark).count() % 2 == 1;
    let tag = front.rfind('<').is_some_and(|open| {
        front[open + 1..].starts_with(|letter: char| letter.is_ascii_alphabetic() || matches!(letter, '/' | '!')) && !front[open..].contains('>')
    });
    if skips || open('`') || open('$') || tag || front.trim_start().starts_with('=') {
        return None;
    }
    let own = pieces(&text[line.range.clone()]).into_iter().find(|piece| piece.range.contains(&(at - start)))?;
    if own.style.code || own.target.is_some_and(|target| !matches!(target, Target::Page(_))) {
        return None;
    }
    let before = front.chars().next_back();
    match mark {
        '"' => {
            let opens =
                before.is_none_or(|letter| letter.is_whitespace() || matches!(letter, '(' | '[' | '{' | '–' | '—' | '-' | '/' | '*' | '=' | '>'));
            let (first, last) = pair(language);
            Some(if opens { first } else { last })
        }
        '\'' if before.is_some_and(char::is_alphabetic) => Some("’"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(front: &str, language: &str) -> Option<&'static str> {
        typed(&format!("{front}\""), front.len(), language)
    }

    #[test]
    fn knows_the_marks_of_a_language() {
        assert_eq!(put("Er sagt ", "de-DE"), Some("„"));
        assert_eq!(put("Er sagt „ja", "de-DE"), Some("“"));
        assert_eq!(put("He says ", "en-US"), Some("“"));
        assert_eq!(put("", "fr-FR"), Some("«\u{a0}"));
        assert_eq!(typed("geht's", 4, "de-DE"), Some("’"));
        assert_eq!(typed("5'", 1, "de-DE"), None);
    }

    #[test]
    fn leaves_code_alone() {
        for front in ["`a ", "```\nx = ", "$a ", "<div class=", "| a | b |\n|---|---|\n| =WENN(A1=", "=wenn("] {
            assert_eq!(put(front, "de-DE"), None, "{front}");
        }
    }
}
