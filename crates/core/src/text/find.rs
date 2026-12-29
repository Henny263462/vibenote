use std::ops::Range;

pub fn find(text: &str, query: &str) -> Vec<Range<usize>> {
    let wanted: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let Some(first) = wanted.first() else { return Vec::new() };
    let (mut found, mut free) = (Vec::new(), 0);
    for (start, letter) in text.char_indices() {
        if start < free || letter.to_lowercase().next() != Some(*first) {
            continue;
        }
        let mut left = wanted.as_slice();
        for (at, letter) in text[start..].char_indices() {
            let same = letter.to_lowercase().all(|small| {
                let hit = left.first() == Some(&small);
                left = left.get(1..).unwrap_or_default();
                hit
            });
            if !same {
                break;
            }
            if left.is_empty() {
                free = start + at + letter.len_utf8();
                found.push(start..free);
                break;
            }
        }
    }
    found
}

pub fn swap(text: &str, found: &[Range<usize>], new: &str) -> String {
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for range in found {
        out.push_str(&text[at..range.start]);
        out.push_str(new);
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}
