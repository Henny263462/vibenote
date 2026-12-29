use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

pub fn cells(line: &str) -> Vec<Range<usize>> {
    let mut bars = Vec::new();
    let (mut escaped, mut wiki) = (false, false);
    for (index, letter) in line.char_indices() {
        match letter {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' if line[index..].starts_with("[[") => wiki = line[index..].contains("]]"),
            ']' => wiki = false,
            '|' if !wiki => bars.push(index),
            _ => {}
        }
    }
    let mut edges = Vec::new();
    let first = line.len() - line.trim_start().len();
    let last = line.trim_end().len();
    if bars.first() != Some(&first) {
        edges.push(0..bars.first().copied().unwrap_or(line.len()));
    }
    edges.extend(bars.windows(2).map(|pair| pair[0] + 1..pair[1]));
    if let Some(bar) = bars.last()
        && bar + 1 < last
    {
        edges.push(bar + 1..line.len());
    }
    edges
        .into_iter()
        .map(|range| {
            let part = &line[range.clone()];
            let front = part.len() - part.trim_start().len();
            let front = if part.trim().is_empty() { front.min(1) } else { front };
            let start = range.start + front;
            start..start + line[start..range.end].trim_end().len()
        })
        .collect()
}

pub fn aligns(rule: &str) -> Vec<Align> {
    let cell = |range: Range<usize>| match (rule[range.clone()].starts_with(':'), rule[range].ends_with(':')) {
        (true, true) => Align::Center,
        (false, true) => Align::Right,
        _ => Align::Left,
    };
    cells(rule).into_iter().map(cell).collect()
}

pub fn tidy(rows: &[Vec<String>], aligns: &[Align]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let wide = |column: usize| rows.iter().filter_map(|row| row.get(column)).map(|cell| cell.chars().count()).max().unwrap_or(0).max(3);
    let line = |row: &Vec<String>| {
        let cell = |column| {
            let text = row.get(column).map(String::as_str).unwrap_or_default();
            format!(" {text}{} |", " ".repeat(wide(column) - text.chars().count()))
        };
        format!("|{}", (0..columns).map(cell).collect::<String>())
    };
    let rule = |column: usize| {
        let long = wide(column);
        match aligns.get(column).copied().unwrap_or_default() {
            Align::Left => format!(" {} |", "-".repeat(long)),
            Align::Center => format!(" :{}: |", "-".repeat(long - 2)),
            Align::Right => format!(" {}: |", "-".repeat(long - 1)),
        }
    };
    let mut out: Vec<String> = rows.iter().map(line).collect();
    out.insert(1.min(out.len()), format!("|{}", (0..columns).map(rule).collect::<String>()));
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(line: &str) -> Vec<&str> {
        cells(line).into_iter().map(|range| &line[range]).collect()
    }

    #[test]
    fn splits_rows_into_cells() {
        assert_eq!(parts("| a | b c |  |"), ["a", "b c", ""]);
        assert_eq!(parts("a | b"), ["a", "b"]);
        assert_eq!(parts(r"| a \| b | [[x|y]] |"), [r"a \| b", "[[x|y]]"]);
        assert_eq!(cells("|  |"), [2..2]);
    }

    #[test]
    fn writes_even_tables() {
        let rows = [vec!["a".into(), "lang".into()], vec!["ü".into()]];
        assert_eq!(tidy(&rows, &[Align::Left, Align::Right]), "| a   | lang |\n| --- | ---: |\n| ü   |      |");
        assert_eq!(aligns("|:-:|--:|---|"), [Align::Center, Align::Right, Align::Left]);
    }
}
