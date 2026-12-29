use crate::words::words;
use crate::{Flaw, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct Rules {
    pub words: bool,
    pub doubles: bool,
    pub spaces: bool,
    pub capitals: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self { words: true, doubles: true, spaces: true, capitals: true }
    }
}

const SHORT: &[&str] = &[
    "abb", "abs", "allg", "art", "aufg", "bes", "betr", "bspw", "bzgl", "bzw", "ca", "chr", "co", "corp", "dr", "etc", "evtl", "ex", "fig", "geb",
    "gem", "gest", "ggf", "hrsg", "inc", "inkl", "insb", "jh", "jr", "kap", "lat", "lt", "ltd", "max", "min", "mind", "mio", "mrd", "mr", "mrs",
    "nr", "no", "prof", "resp", "sek", "sog", "sr", "st", "std", "str", "tab", "tel", "ugs", "urspr", "usf", "usw", "vgl", "vs", "zit", "zzgl",
];

pub fn look(text: &str, rules: Rules, language: &str) -> Vec<Flaw> {
    let mut out = Vec::new();
    let mut add = |range, kind| out.push(Flaw { range, kind, language: language.into() });
    let words = words(text);
    for pair in words.windows(2) {
        let between = &text[pair[0].end..pair[1].start];
        let (one, two) = (&text[pair[0].clone()], &text[pair[1].clone()]);
        let blank = !between.is_empty() && between.chars().all(|letter| letter == ' ');
        if rules.doubles && blank && one.chars().count() > 1 && one.to_lowercase() == two.to_lowercase() {
            add(pair[0].start..pair[1].end, Kind::Double);
        }
        let small = two.chars().next().is_some_and(char::is_lowercase) && !two.contains('.');
        if rules.capitals && small && ends(between, one) {
            add(pair[1].clone(), Kind::Capital);
        }
    }
    if rules.spaces {
        let mut at = 0;
        while let Some(found) = text[at..].find("  ") {
            let start = at + found;
            let end = start + text[start..].bytes().take_while(|byte| *byte == b' ').count();
            if !text[..start].trim().is_empty() && end < text.len() {
                add(start..end, Kind::Space);
            }
            at = end;
        }
    }
    out
}

fn ends(between: &str, before: &str) -> bool {
    let mut letters = between.chars();
    let mark = letters.next();
    let spaces = letters.as_str();
    if spaces.is_empty() || !spaces.chars().all(|letter| letter == ' ') {
        return false;
    }
    match mark {
        Some('.') => before.chars().count() > 1 && !before.contains('.') && !SHORT.contains(&before.to_lowercase().as_str()),
        Some('!' | '?') => true,
        _ => false,
    }
}

pub fn upper(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(&str, Kind)> {
        look(text, Rules::default(), "de-DE").into_iter().map(|flaw| (&text[flaw.range], flaw.kind)).collect()
    }

    #[test]
    fn finds_slips() {
        assert_eq!(found("Das ist ist gut."), [("ist ist", Kind::Double)]);
        assert_eq!(found("Das  ist  gut  "), [("  ", Kind::Space), ("  ", Kind::Space)]);
        assert_eq!(found("Es regnet. wir gehen! ja"), [("wir", Kind::Capital), ("ja", Kind::Capital)]);
    }

    #[test]
    fn leaves_what_is_right() {
        for text in
            ["Siehe Nr. drei und z.B. diese", "Am 3. und 4. gehen wir", "Er ging ... weiter", "Punkt. Neuer", "Ja, ja", "usw. und so", "  drin"]
        {
            assert_eq!(found(text), [], "{text}");
        }
    }
}
