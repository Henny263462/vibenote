use super::{Index, Note};
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub title: String,
    pub line: String,
    pub marks: Vec<Range<usize>>,
    pub score: i64,
}

#[derive(Debug, PartialEq)]
enum Term {
    Word(String),
    Tag(String),
    Title(String),
    Folder(String),
    Open,
    Done,
}

fn terms(query: &str) -> Vec<(bool, Term)> {
    let mut words = Vec::new();
    let (mut word, mut quoted) = (String::new(), false);
    for letter in query.chars() {
        match letter {
            '"' => quoted = !quoted,
            letter if letter.is_whitespace() && !quoted => words.push(std::mem::take(&mut word)),
            letter => word.extend(letter.to_lowercase()),
        }
    }
    words.push(word);
    let term = |word: String| {
        let (wanted, word) = match word.strip_prefix('-') {
            Some(rest) if !rest.is_empty() => (false, rest.to_string()),
            _ => (true, word),
        };
        let part = |names: &[&str]| names.iter().find_map(|name| word.strip_prefix(name)).map(String::from);
        let term = if let Some(tag) = part(&["tag:#", "tag:", "#"]).filter(|tag| !tag.is_empty()) {
            Term::Tag(tag)
        } else if let Some(title) = part(&["title:", "titel:"]) {
            Term::Title(title)
        } else if let Some(folder) = part(&["path:", "folder:", "pfad:", "ordner:"]) {
            Term::Folder(folder)
        } else {
            match word.as_str() {
                "is:open" | "task:open" | "ist:offen" | "aufgabe:offen" => Term::Open,
                "is:done" | "task:done" | "ist:erledigt" | "aufgabe:erledigt" => Term::Done,
                _ => Term::Word(word),
            }
        };
        (wanted, term)
    };
    words.into_iter().filter(|word| !word.is_empty()).map(term).collect()
}

impl Index {
    pub fn search(&self, query: &str, most: usize) -> Vec<Hit> {
        let terms = terms(query);
        if terms.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<Hit> = self.notes.values().filter_map(|note| hit(note, &terms)).collect();
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| crate::names::natural(&a.title, &b.title)));
        hits.truncate(most);
        hits
    }
}

fn hit(note: &Arc<Note>, terms: &[(bool, Term)]) -> Option<Hit> {
    let (title, text) = (note.title.to_lowercase(), note.plain.to_lowercase());
    let mut score = 0;
    for (wanted, term) in terms {
        let points = match term {
            Term::Word(word) => {
                let inside = text.matches(word.as_str()).count().min(20) as i64;
                let named =
                    if title == *word { 200 } else { title.starts_with(word.as_str()) as i64 * 100 + title.contains(word.as_str()) as i64 * 50 };
                inside + named
            }
            Term::Tag(tag) => note.tags.iter().any(|known| under(&known.to_lowercase(), tag)) as i64 * 10,
            Term::Title(word) => title.contains(word.as_str()) as i64 * 50,
            Term::Folder(word) => note.path.to_lowercase().contains(word.as_str()) as i64,
            Term::Open => note.todos.iter().filter(|todo| !todo.done).count() as i64,
            Term::Done => note.todos.iter().filter(|todo| todo.done).count() as i64,
        };
        if (points > 0) != *wanted {
            return None;
        }
        score += points;
    }
    let words: Vec<&str> =
        terms.iter().filter_map(|(wanted, term)| if let (true, Term::Word(word)) = (wanted, term) { Some(word.as_str()) } else { None }).collect();
    let rows = || note.plain.lines().filter(|row| !row.trim().is_empty());
    let count = |row: &str| words.iter().filter(|word| row.contains(**word)).count();
    let best = rows().map(|row| (count(&row.to_lowercase()), row)).rev().max_by_key(|(count, _)| *count).map(|(_, row)| row);
    let (line, marks) = excerpt(best.unwrap_or_default(), &words);
    Some(Hit { path: note.path.clone(), title: note.title.clone(), line, marks, score })
}

fn under(tag: &str, wanted: &str) -> bool {
    tag == wanted || tag.strip_prefix(wanted).is_some_and(|rest| rest.starts_with('/'))
}

fn excerpt(row: &str, words: &[&str]) -> (String, Vec<Range<usize>>) {
    let row = row.trim();
    let first = words.iter().filter_map(|word| find(row, word, 0)).map(|range| range.start).min().unwrap_or(0);
    let start = row[..first].char_indices().rev().nth(39).map_or(0, |(index, _)| index);
    let end = row[start..].char_indices().nth(140).map_or(row.len(), |(index, _)| start + index);
    let front = if start > 0 { "…" } else { "" };
    let line = format!("{front}{}{}", &row[start..end], if end < row.len() { "…" } else { "" });
    let mut marks = Vec::new();
    for word in words {
        let mut at = 0;
        while let Some(range) = find(&line, word, at) {
            at = range.end;
            marks.push(range);
        }
    }
    marks.sort_by_key(|mark| (mark.start, mark.end));
    marks.dedup_by(|next, last| next.start < last.end);
    (line, marks)
}

fn find(text: &str, word: &str, from: usize) -> Option<Range<usize>> {
    text[from..].char_indices().map(|(index, _)| from + index).find_map(|start| {
        let mut wanted = word.chars();
        let mut next = wanted.next()?;
        for (index, letter) in text[start..].char_indices() {
            for lower in letter.to_lowercase() {
                if lower != next {
                    return None;
                }
                match wanted.next() {
                    Some(letter) => next = letter,
                    None => return Some(start..start + index + letter.len_utf8()),
                }
            }
        }
        None
    })
}

pub fn fuzzy(query: &str, name: &str) -> Option<(i64, Vec<usize>)> {
    let letters: Vec<(usize, char)> = name.char_indices().collect();
    let lower: Vec<char> = letters.iter().map(|(_, letter)| letter.to_lowercase().next().unwrap_or(*letter)).collect();
    let (mut at, mut score, mut places) = (0, 0, Vec::new());
    for wanted in query.chars().filter(|letter| !letter.is_whitespace()).flat_map(char::to_lowercase) {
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
