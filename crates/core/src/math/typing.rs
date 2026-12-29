use super::read::script;
use super::words::spelled;
use super::{Atom, Editor, Face, Row, read, sums};

const PAIRS: &[(&str, char, &str)] =
    &[("<", '=', "\\le"), (">", '=', "\\ge"), ("!", '=', "\\ne"), ("-", '>', "\\to"), ("=", '>', "\\Rightarrow"), ("+", '-', "\\pm")];

fn parts(atom: &Atom) -> bool {
    let Face::Sign(text) = &atom.face else { return false };
    matches!(
        text.as_str(),
        "+" | "-" | "=" | "<" | ">" | "," | ";" | ":" | "\\le" | "\\ge" | "\\ne" | "\\to" | "\\pm" | "\\approx" | "\\Rightarrow" | "\\in"
    )
}

impl Editor {
    pub fn write(&mut self, text: &str) {
        for letter in text.chars() {
            self.press(letter);
        }
    }

    fn in_words(&self) -> bool {
        self.parent().is_some_and(|(atom, _)| matches!(&atom.face, Face::Over(name) if name.starts_with("\\text") || name == "\\mathrm"))
    }

    fn press(&mut self, letter: char) {
        if self.in_words() {
            if !"{}$\\%#&".contains(letter) {
                self.cut();
                self.sign(&letter.to_string());
            }
            return;
        }
        if !letter.is_alphabetic() && letter != '\\' && self.settle() && letter == ' ' {
            return;
        }
        match letter {
            ' ' if self.solve() => {}
            ' ' if self.place.at == self.row().len() => drop(self.leave()),
            ' ' | '\n' | '\r' | '\t' => {}
            '/' => self.divide(),
            '_' if self.is_low_hole() => {}
            '^' if self.is_low_hole() => {
                self.leave();
                self.script(true);
            }
            '^' | '_' => self.script(letter == '^'),
            '(' if self.is_fresh_hole() => {}
            '(' => self.put("\\left(\\right)"),
            '[' => self.put("\\left[\\right]"),
            '{' => self.put("\\left\\{\\right\\}"),
            '|' if self.closes("|") => drop(self.leave()),
            '|' => self.put("\\left|\\right|"),
            ')' | ']' | '}'
                if self.closes(match letter {
                    '}' => "\\}",
                    ']' => "]",
                    _ => ")",
                }) =>
            {
                self.leave();
            }
            ')' if self.leaves_hole() => drop(self.leave()),
            '}' => {}
            '*' => self.put("\\cdot"),
            '²' | '³' => {
                self.script(true);
                self.press(if letter == '²' { '2' } else { '3' });
                self.leave();
            }
            '%' | '#' | '&' | '$' => self.put(&format!("\\{letter}")),
            '°' => self.put("^{\\circ}"),
            '√' => self.put("\\sqrt{}"),
            '·' => self.put("\\cdot"),
            '±' => self.put("\\pm"),
            '∞' => self.put("\\infty"),
            'π' => self.put("\\pi"),
            _ => {
                self.cut();
                let last = self.place.at.checked_sub(1).map(|index| &self.row()[index]);
                let joined = PAIRS.iter().find(|(first, second, _)| *second == letter && last.is_some_and(|last| last.is(first)));
                if let Some((_, _, latex)) = joined {
                    self.erase(false);
                    self.sign(latex);
                } else {
                    self.sign(&letter.to_string());
                }
            }
        }
    }

    fn sign(&mut self, text: &str) {
        let at = self.place.at;
        self.row_mut().insert(at, Atom::sign(text));
        self.place.at += 1;
    }

    fn closes(&self, wanted: &str) -> bool {
        let end = self.place.at == self.row().len();
        end && self.parent().is_some_and(|(atom, _)| matches!(&atom.face, Face::Fence(_, right) if right == wanted))
    }

    fn is_fresh_hole(&self) -> bool {
        self.row().is_empty() && self.parent().is_some_and(|(atom, _)| matches!(atom.face, Face::Root))
    }

    fn is_low_hole(&self) -> bool {
        let low = |(atom, child): (&Atom, usize)| child == 0 && matches!(atom.face, Face::Big(_) | Face::Limit(_) | Face::Down);
        self.row().is_empty() && self.parent().is_some_and(low)
    }

    fn leaves_hole(&self) -> bool {
        self.place.at == self.row().len() && self.parent().is_some_and(|(atom, _)| matches!(atom.face, Face::Root))
    }

    pub fn settle(&mut self) -> bool {
        let at = self.place.at;
        let row = self.row();
        let letters: Vec<char> = row[..at].iter().rev().map_while(Atom::letter).collect::<Vec<_>>().into_iter().rev().collect();
        let start = letters.iter().rposition(|letter| *letter == '\\').unwrap_or(0);
        let found = (start..letters.len().saturating_sub(1))
            .find_map(|from| Some((letters.len() - from, spelled(&letters[from..].iter().collect::<String>())?)));
        let Some((count, latex)) = found else { return false };
        self.row_mut().drain(at - count..at);
        self.place.at = at - count;
        self.anchor = None;
        self.insert(read(&latex), Row::new());
        true
    }

    fn script(&mut self, up: bool) {
        self.anchor = None;
        let at = self.place.at;
        let row = self.row_mut();
        let rest = row.split_off(at);
        let before = row.len();
        script(row, up, Row::new());
        let index = row.len() - 1;
        let fresh = row.len() > before;
        let child = match row[index].face {
            Face::Both | Face::Big(_) => up as usize,
            _ => 0,
        };
        row.extend(rest);
        self.place.path.push((index, child));
        self.place.at = if fresh { 0 } else { self.row().len() };
    }

    fn divide(&mut self) {
        let mut top = self.cut();
        if top.is_empty() {
            let at = self.place.at;
            let row = self.row();
            let start = row[..at].iter().rposition(parts).map_or(0, |index| index + 1);
            top = self.row_mut().drain(start..at).collect();
            self.place.at = start;
        }
        if let [only] = &top[..]
            && matches!(&only.face, Face::Fence(left, _) if left == "(")
        {
            top = only.rows[0].clone();
        }
        let (at, empty) = (self.place.at, top.is_empty());
        self.row_mut().insert(at, Atom::new(Face::Fraction, vec![top, Row::new()]));
        self.place.path.push((at, !empty as usize));
        self.place.at = 0;
    }

    fn solve(&mut self) -> bool {
        let at = self.place.at;
        if at == 0 || !self.row()[at - 1].is("=") {
            return false;
        }
        let Some(answer) = sums::plain(&self.row()[..at]).and_then(|text| crate::calc::answer(&text, text.len())) else { return false };
        answer.chars().for_each(|letter| if letter == ',' { self.sign("{,}") } else { self.sign(&letter.to_string()) });
        true
    }
}
