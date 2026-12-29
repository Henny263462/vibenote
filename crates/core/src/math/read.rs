use super::words::{ACCENTS, BIG, LIMITS};
use super::{Atom, Face, Row};

struct Reader<'a> {
    text: &'a str,
    at: usize,
    deep: usize,
}

#[derive(Debug, PartialEq)]
enum End {
    Text,
    Brace,
    Bracket,
    Right,
    Cell,
    Line,
    Env,
}

const TABLES: &[&str] = &["matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix", "cases", "aligned"];

pub fn read(text: &str) -> Row {
    let mut reader = Reader { text, at: 0, deep: 0 };
    let clean = !["%", "\\def", "\\over", "\\newcommand", "\\begin{align", "\\begin{array"].iter().any(|word| has(text, word));
    match reader.row(false) {
        Some((row, End::Text)) if clean => row,
        _ => vec![Atom::new(Face::Raw(text.trim().into()), Vec::new())],
    }
}

fn has(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let next = text[at + word.len()..].chars().next();
        let ends = !word.starts_with("\\def") && !word.starts_with("\\over") || next.is_none_or(|next| !next.is_ascii_alphabetic());
        ends && (word != "%" || !text[..at].ends_with('\\'))
    })
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn eat(&mut self, wanted: &str) -> bool {
        let found = self.text[self.at..].starts_with(wanted);
        self.at += if found { wanted.len() } else { 0 };
        found
    }

    fn space(&mut self) {
        let rest = &self.text[self.at..];
        self.at += rest.len() - rest.trim_start().len();
    }

    fn word(&mut self) -> &'a str {
        let start = self.at;
        self.at += 1;
        let letters = self.text[self.at..].bytes().take_while(u8::is_ascii_alphabetic).count();
        self.at += if letters > 0 { letters } else { self.peek().map_or(0, char::len_utf8) };
        &self.text[start..self.at]
    }

    fn row(&mut self, bracket: bool) -> Option<(Row, End)> {
        self.deep += 1;
        if self.deep > 40 {
            return None;
        }
        let mut row = Row::new();
        let end = loop {
            self.space();
            let Some(letter) = self.peek() else { break End::Text };
            match letter {
                '}' => {
                    self.at += 1;
                    break End::Brace;
                }
                ']' if bracket => {
                    self.at += 1;
                    break End::Bracket;
                }
                '&' => {
                    self.at += 1;
                    break End::Cell;
                }
                '{' => {
                    self.at += 1;
                    row.extend(self.row(false).filter(|(_, end)| *end == End::Brace)?.0);
                }
                '^' | '_' => {
                    self.at += 1;
                    let inner = self.part()?;
                    script(&mut row, letter == '^', inner);
                }
                '\'' => {
                    self.at += 1;
                    row.push(Atom::sign("'"));
                }
                '\\' => {
                    if let Some(end) = self.command(&mut row)? {
                        break end;
                    }
                }
                _ => {
                    self.at += letter.len_utf8();
                    row.push(Atom::sign(letter));
                }
            }
        };
        self.deep -= 1;
        Some((row, end))
    }

    fn part(&mut self) -> Option<Row> {
        self.space();
        match self.peek()? {
            '{' => {
                self.at += 1;
                self.row(false).filter(|(_, end)| *end == End::Brace).map(|(row, _)| row)
            }
            '\\' => {
                let mut row = Row::new();
                self.command(&mut row)?.is_none().then_some(row)
            }
            '}' | '&' => None,
            letter => {
                self.at += letter.len_utf8();
                Some(vec![Atom::sign(letter)])
            }
        }
    }

    fn command(&mut self, row: &mut Row) -> Option<Option<End>> {
        let word = self.word();
        let atom = match word {
            "\\\\" => return Some(Some(End::Line)),
            "\\right" => return Some(Some(End::Right)),
            "\\end" => return Some(Some(End::Env)),
            "\\frac" | "\\dfrac" | "\\tfrac" | "\\cfrac" => Atom::new(Face::Fraction, vec![self.part()?, self.part()?]),
            "\\sqrt" => {
                self.space();
                if self.eat("[") {
                    let grade = self.row(true).filter(|(_, end)| *end == End::Bracket)?.0;
                    Atom::new(Face::Grade, vec![grade, self.part()?])
                } else {
                    Atom::new(Face::Root, vec![self.part()?])
                }
            }
            "\\left" => {
                let left = self.fence()?;
                let inner = self.row(false).filter(|(_, end)| *end == End::Right)?.0;
                Atom::new(Face::Fence(left, self.fence()?), vec![inner])
            }
            "\\begin" => self.table()?,
            "\\displaystyle" | "\\limits" | "\\nolimits" => return Some(None),
            "\\text" | "\\mathrm" | "\\textbf" | "\\mathbf" | "\\operatorname" => {
                self.space();
                let inner = self.braces()?;
                if inner.contains(['\\', '$', '{']) {
                    Atom::new(Face::Raw(format!("{word}{{{inner}}}")), Vec::new())
                } else {
                    Atom::new(Face::Over(word.into()), vec![inner.chars().map(Atom::sign).collect()])
                }
            }
            _ if BIG.contains(&word) => Atom::new(Face::Big(word.into()), vec![Row::new(), Row::new()]),
            _ if LIMITS.contains(&word) => Atom::new(Face::Limit(word.into()), vec![Row::new()]),
            _ if ACCENTS.contains(&word) => Atom::new(Face::Over(word.into()), vec![self.part()?]),
            _ => {
                let mut raw = word.to_string();
                while word.len() > 2 && self.peek() == Some('{') {
                    raw += &format!("{{{}}}", self.braces()?);
                }
                if raw.len() > word.len() { Atom::new(Face::Raw(raw), Vec::new()) } else { Atom::sign(raw) }
            }
        };
        row.push(atom);
        Some(None)
    }

    fn fence(&mut self) -> Option<String> {
        self.space();
        if self.peek()? == '\\' {
            return Some(self.word().into());
        }
        let letter = self.peek()?;
        self.at += letter.len_utf8();
        Some(letter.into())
    }

    fn braces(&mut self) -> Option<&'a str> {
        let start = self.at;
        let mut depth = 0;
        for (index, letter) in self.text[start..].char_indices() {
            let free = !self.text[..start + index].ends_with('\\');
            match letter {
                '{' if free => depth += 1,
                '}' if free && depth == 1 => {
                    self.at = start + index + 1;
                    return Some(&self.text[start + 1..start + index]);
                }
                '}' if free => depth -= 1,
                _ if depth == 0 => return None,
                _ => {}
            }
        }
        None
    }

    fn table(&mut self) -> Option<Atom> {
        let name = self.braces().filter(|name| TABLES.contains(name))?;
        let mut rows: Vec<Vec<Row>> = vec![Vec::new()];
        loop {
            let (cell, end) = self.row(false)?;
            rows.last_mut()?.push(cell);
            match end {
                End::Cell => {}
                End::Line => rows.push(Vec::new()),
                End::Env => break,
                _ => return None,
            }
        }
        self.braces().filter(|other| *other == name)?;
        if rows.len() > 1 && rows.last().is_some_and(|row| row.iter().all(Vec::is_empty) && row.len() < 2) {
            rows.pop();
        }
        let wide = rows.iter().map(Vec::len).max()?;
        rows.iter_mut().for_each(|row| row.resize(wide, Row::new()));
        Some(Atom::new(Face::Table(name.into(), wide), rows.into_iter().flatten().collect()))
    }
}

pub(super) fn script(row: &mut Row, up: bool, inner: Row) {
    if let Some(last) = row.last_mut() {
        match last.face {
            Face::Big(_) if last.rows[up as usize].is_empty() => return last.rows[up as usize] = inner,
            Face::Limit(_) if !up && last.rows[0].is_empty() => return last.rows[0] = inner,
            Face::Down if up => {
                let below = std::mem::take(&mut last.rows[0]);
                *last = Atom::new(Face::Both, vec![below, inner]);
                return;
            }
            Face::Up if !up => {
                let above = std::mem::take(&mut last.rows[0]);
                *last = Atom::new(Face::Both, vec![inner, above]);
                return;
            }
            _ => {}
        }
    }
    row.push(Atom::new(if up { Face::Up } else { Face::Down }, vec![inner]));
}
