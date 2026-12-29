mod office;
mod pack;
mod pdf;

pub use office::{can_show, shown};
pub use pack::Rows;

use std::path::Path;

const MOST: usize = 3_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Pdf,
    Words,
    Slides,
    Cells,
    Plain,
    Other,
}

pub fn ending(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    name.rsplit_once('.').map(|(_, ending)| ending.to_lowercase()).unwrap_or_default()
}

pub fn sort_of(name: &str) -> Sort {
    match ending(name).as_str() {
        "pdf" => Sort::Pdf,
        "docx" | "docm" | "doc" | "dotx" | "rtf" | "odt" => Sort::Words,
        "pptx" | "pptm" | "ppt" | "ppsx" | "potx" | "odp" => Sort::Slides,
        "xlsx" | "xlsm" | "xls" | "ods" => Sort::Cells,
        "txt" | "csv" | "tsv" | "log" | "tex" | "bib" => Sort::Plain,
        _ => Sort::Other,
    }
}

pub fn is_paged(name: &str) -> bool {
    matches!(sort_of(name), Sort::Pdf | Sort::Words | Sort::Slides | Sort::Cells)
}

pub fn text(path: &Path) -> Option<String> {
    let name = path.to_string_lossy();
    let mut text = match sort_of(&name) {
        Sort::Pdf => pdf::text(path)?,
        Sort::Words | Sort::Slides | Sort::Cells => pack::text(path, &ending(&name))?,
        Sort::Plain => {
            let small = std::fs::metadata(path).ok()?.len() < MOST as u64;
            String::from_utf8_lossy(&small.then(|| std::fs::read(path).ok())??).into_owned()
        }
        Sort::Other => return None,
    };
    if text.len() > MOST {
        let end = (0..=MOST).rev().find(|end| text.is_char_boundary(*end))?;
        text.truncate(end);
    }
    Some(text)
}

pub fn rows(path: &Path) -> Option<Rows> {
    let name = path.to_string_lossy();
    match ending(&name).as_str() {
        "xlsx" | "xlsm" => pack::sheets(path)?.into_iter().find(|rows| !rows.is_empty()),
        "csv" | "tsv" => Some(split(&text(path)?)),
        _ => None,
    }
}

pub fn split(text: &str) -> Rows {
    let head = text.lines().next().unwrap_or_default();
    split_by(text, ['\t', ';', ','].into_iter().max_by_key(|mark| (head.matches(*mark).count(), *mark == '\t')).unwrap_or(','))
}

pub fn split_by(text: &str, mark: char) -> Rows {
    let (mut rows, mut cell, mut quoted): (Rows, String, bool) = (vec![Vec::new()], String::new(), false);
    let mut letters = text.chars().filter(|letter| *letter != '\r').peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '"' if quoted && letters.peek() == Some(&'"') => cell.extend(letters.next()),
            '"' if quoted || cell.is_empty() => quoted = !quoted,
            _ if quoted => cell.push(letter),
            _ if letter == mark || letter == '\n' => {
                rows.last_mut().expect("row").push(std::mem::take(&mut cell));
                if letter == '\n' {
                    rows.push(Vec::new());
                }
            }
            _ => cell.push(letter),
        }
    }
    let last = rows.last_mut().expect("row");
    if !cell.is_empty() || !last.is_empty() {
        last.push(cell);
    }
    if rows.last().is_some_and(Vec::is_empty) {
        rows.pop();
    }
    rows
}

#[cfg(test)]
mod tests;
