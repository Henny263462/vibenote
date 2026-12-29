use crate::words::{counts, words};
use crate::{Checker, Flaw, Kind, Wish, rules};
use std::ops::Range;

fn is_own(word: &str, wish: &Wish) -> bool {
    let has = |word: &str| wish.own.contains(word);
    let small = || {
        let mut letters = word.chars();
        letters.next().map(|first| first.to_lowercase().chain(letters).collect::<String>())
    };
    has(word) || small().is_some_and(|word| has(&word))
}

pub fn look(checker: &mut Checker, text: &str, wish: &Wish) -> Vec<Flaw> {
    let all: Vec<Range<usize>> = words(text).into_iter().filter(|range| counts(&text[range.clone()])).collect();
    let mut votes: Vec<(&String, Vec<Range<usize>>)> = Vec::new();
    for language in &wish.languages {
        if !checker.speaks(language) {
            continue;
        }
        let odd = all.iter().filter(|range| {
            let word = &text[(*range).clone()];
            !is_own(word, wish) && !checker.knows(language, word, text[range.end..].starts_with('.'))
        });
        votes.push((language, odd.cloned().collect()));
        if votes.last().is_some_and(|(_, odd)| odd.is_empty()) {
            break;
        }
    }
    let first = wish.languages.first().map(String::as_str).unwrap_or_default();
    let Some(best) = (0..votes.len()).min_by_key(|index| votes[*index].1.len()) else {
        return rules::look(text, wish.rules, first);
    };
    let (language, mut odd) = votes.swap_remove(best);
    let mut out = rules::look(text, wish.rules, language);
    if !wish.rules.words {
        return out;
    }
    let guests: Vec<Range<usize>> = odd.iter().filter(|range| votes.iter().any(|(_, others)| !others.contains(range))).cloned().collect();
    if guests.len() > 1 || all.len() <= 3 {
        odd.retain(|range| !guests.contains(range));
    }
    let foreign = all.len() >= 4 && odd.len() * 10 > all.len() * 6;
    if !foreign {
        out.extend(odd.into_iter().map(|range| Flaw { range, kind: Kind::Word, language: language.clone() }));
    }
    out.sort_by_key(|flaw| flaw.range.start);
    out
}
