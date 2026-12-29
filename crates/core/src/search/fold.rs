use unicode_normalization::UnicodeNormalization;

pub fn small(letter: char) -> char {
    folded(letter).next().unwrap_or(letter)
}

fn folded(letter: char) -> impl Iterator<Item = char> {
    let pair = match letter {
        'ß' | 'ẞ' => "ss",
        'æ' | 'Æ' => "ae",
        'œ' | 'Œ' => "oe",
        'ø' | 'Ø' => "o",
        'ł' | 'Ł' => "l",
        'đ' | 'Đ' => "d",
        _ => "",
    };
    let own =
        (pair.is_empty()).then(|| std::iter::once(letter).nfd().filter(|part| !('\u{300}'..='\u{36f}').contains(part)).flat_map(char::to_lowercase));
    pair.chars().chain(own.into_iter().flatten())
}

pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if letter.is_ascii() { out.push(letter.to_ascii_lowercase()) } else { out.extend(folded(letter)) }
    }
    out
}

pub fn places(text: &str) -> (String, Vec<usize>) {
    let (mut out, mut spots) = (String::new(), Vec::new());
    for (at, letter) in text.char_indices() {
        for part in folded(letter) {
            out.push(part);
            spots.extend(std::iter::repeat_n(at, part.len_utf8()));
        }
    }
    spots.push(text.len());
    (out, spots)
}

pub fn forms(word: &str) -> Vec<String> {
    let word = fold(word);
    let bare = word.replace("ae", "a").replace("oe", "o").replace("ue", "u");
    let mut forms = vec![word];
    if bare != forms[0] {
        forms.push(bare);
    }
    forms
}

pub fn far(one: &[char], two: &[char], most: usize) -> usize {
    if one.len().abs_diff(two.len()) > most {
        return most + 1;
    }
    let mut older: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=two.len()).collect();
    for (row, a) in one.iter().enumerate() {
        let mut now = vec![row + 1];
        for (column, b) in two.iter().enumerate() {
            let mut best = (last[column] + (a != b) as usize).min(last[column + 1] + 1).min(now[column] + 1);
            if row > 0 && column > 0 && *a == two[column - 1] && one[row - 1] == *b {
                best = best.min(older[column - 1] + 1);
            }
            now.push(best);
        }
        if now.iter().min().is_some_and(|least| *least > most) {
            return most + 1;
        }
        older = std::mem::replace(&mut last, now);
    }
    last[two.len()]
}
