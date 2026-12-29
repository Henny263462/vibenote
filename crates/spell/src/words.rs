use std::ops::Range;

fn is_letter(letter: char) -> bool {
    letter.is_alphabetic() || matches!(letter, '\u{300}'..='\u{36f}' | '\u{ad}')
}

fn is_joint(letter: char) -> bool {
    matches!(letter, '\'' | '’' | '-' | '\u{2011}')
}

fn run(text: &str) -> usize {
    text.char_indices().find(|(_, letter)| !is_letter(*letter)).map_or(text.len(), |(at, _)| at)
}

pub fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let Some(letter) = text[at..].chars().next() else { break };
        if !is_letter(letter) {
            at += letter.len_utf8();
            continue;
        }
        let start = at;
        let mut length = run(&text[at..]);
        at += length;
        while let Some(joint) = text[at..].chars().next() {
            let next = run(&text[at + joint.len_utf8()..]);
            let few = |part: &str| part.chars().count() <= 2;
            let after = &text[at + joint.len_utf8()..][..next];
            let joins = is_joint(joint) || joint == '.' && few(&text[at - length..at]) && few(after);
            if next == 0 || !joins {
                break;
            }
            at += joint.len_utf8() + next;
            length = next;
        }
        let touches = |letter: Option<char>| letter.is_some_and(char::is_numeric);
        if !touches(text[..start].chars().next_back()) && !touches(text[at..].chars().next()) {
            out.push(start..at);
        }
    }
    out
}

pub fn counts(word: &str) -> bool {
    let letters = word.chars().filter(|letter| letter.is_alphabetic());
    if letters.clone().count() < 2 || letters.clone().all(char::is_uppercase) {
        return false;
    }
    let mut before = None;
    !word.chars().any(|letter| {
        let inner = letter.is_uppercase() && before.is_some_and(char::is_alphabetic);
        before = Some(letter);
        inner
    })
}

pub fn clean(word: &str) -> String {
    word.chars()
        .filter(|letter| *letter != '\u{ad}')
        .map(|letter| match letter {
            '’' => '\'',
            '\u{2011}' => '-',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<&str> {
        words(text).into_iter().map(|range| &text[range]).collect()
    }

    #[test]
    fn splits_like_people_do() {
        assert_eq!(found("Das ist z.B. ein Test."), ["Das", "ist", "z.B", "ein", "Test"]);
        assert_eq!(found("Mathe-Heft, geht's? \"Ja\""), ["Mathe-Heft", "geht's", "Ja"]);
        assert_eq!(found("H2O und 3D sowie 3-fach"), ["und", "sowie", "fach"]);
        assert_eq!(found("Ende.Neuer Satz – äöü"), ["Ende", "Neuer", "Satz", "äöü"]);
        assert_eq!(found("- a' -b-"), ["a", "b"]);
    }

    #[test]
    fn leaves_names_of_things_alone() {
        assert!(["NATO", "a", "GmbH", "VibeNote", "iPhone"].iter().all(|word| !counts(word)));
        assert!(["Haus", "wo", "Mathe-Heft", "Ägypten"].iter().all(|word| counts(word)));
    }
}
