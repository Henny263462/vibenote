use super::fold::small;

pub fn fuzzy(query: &str, name: &str) -> Option<(i64, Vec<usize>)> {
    let letters: Vec<(usize, char)> = name.char_indices().collect();
    let lower: Vec<char> = letters.iter().map(|(_, letter)| small(*letter)).collect();
    let (mut at, mut score, mut places) = (0, 0, Vec::new());
    for wanted in query.chars().filter(|letter| !letter.is_whitespace()).map(small) {
        let starts = |index: &usize| *index == 0 || !lower[index - 1].is_alphanumeric();
        let follows = at < lower.len() && at > 0 && lower[at] == wanted;
        let found =
            if follows { Some(at) } else { (at..lower.len()).filter(|index| lower[*index] == wanted).min_by_key(|index| (!starts(index), *index)) }?;
        score += if follows { 12 } else { 2 } + if starts(&found) { 10 } else { 0 } - (found - at).min(8) as i64;
        places.push(letters[found].0);
        at = found + 1;
    }
    Some((score - letters.len() as i64 / 4, places))
}
