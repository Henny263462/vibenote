use super::{Atom, Face, Place, Row};

pub const CARET: &str = "\\textcolor{#010203}{\\rule[-0.22em]{0.02em}{0.95em}}";

pub struct Look<'a> {
    pub marks: &'a [&'a Place],
    pub hole: &'a dyn Fn(bool) -> String,
}

pub fn write(row: &Row) -> String {
    let look = Look { marks: &[], hole: &|_| String::new() };
    let mut out = String::new();
    look.row(row, &mut Place::default(), &mut out);
    out
}

fn add(out: &mut String, text: &str) {
    let open = out.rfind('\\').is_some_and(|at| at + 1 < out.len() && out[at + 1..].bytes().all(|byte| byte.is_ascii_alphabetic()));
    if open && text.starts_with(|letter: char| letter.is_ascii_alphabetic()) {
        out.push(' ');
    }
    out.push_str(text);
}

impl Look<'_> {
    pub fn row(&self, row: &Row, place: &mut Place, out: &mut String) {
        let mark = |at: usize, place: &Place, out: &mut String| {
            let here = |mark: &&&Place| mark.at == at && mark.path == place.path;
            self.marks.iter().filter(here).for_each(|_| add(out, CARET));
        };
        if row.is_empty() {
            let here = self.marks.iter().any(|mark| mark.path == place.path);
            mark(0, place, out);
            return add(out, &(self.hole)(here));
        }
        for (index, atom) in row.iter().enumerate() {
            mark(index, place, out);
            let bare = index == 0 && matches!(atom.face, Face::Up | Face::Down | Face::Both);
            if bare {
                out.push_str("{}");
            }
            self.atom(atom, index, place, out);
        }
        mark(row.len(), place, out);
    }

    fn atom(&self, atom: &Atom, index: usize, place: &mut Place, out: &mut String) {
        let inner = |child: usize, place: &mut Place, out: &mut String| {
            place.path.push((index, child));
            self.row(&atom.rows[child], place, out);
            place.path.pop();
        };
        let mut braced = |child: usize, out: &mut String| {
            out.push('{');
            inner(child, place, out);
            out.push('}');
        };
        match &atom.face {
            Face::Sign(text) | Face::Raw(text) => add(out, text),
            Face::Fraction => {
                out.push_str("\\frac");
                braced(0, out);
                braced(1, out);
            }
            Face::Root => {
                out.push_str("\\sqrt");
                braced(0, out);
            }
            Face::Grade => {
                out.push_str("\\sqrt[");
                let mut grade = String::new();
                braced(0, &mut grade);
                out.push_str(if grade.contains(']') { &grade } else { &grade[1..grade.len() - 1] });
                out.push(']');
                braced(1, out);
            }
            Face::Up | Face::Down => {
                out.push(if atom.face == Face::Up { '^' } else { '_' });
                braced(0, out);
            }
            Face::Both => {
                out.push('_');
                braced(0, out);
                out.push('^');
                braced(1, out);
            }
            Face::Big(name) | Face::Limit(name) => {
                add(out, name);
                for child in 0..atom.rows.len() {
                    let mut part = String::new();
                    braced(child, &mut part);
                    if part != "{}" {
                        out.push(if child == 0 { '_' } else { '^' });
                        out.push_str(&part);
                    }
                }
            }
            Face::Over(name) => {
                add(out, name);
                braced(0, out);
            }
            Face::Fence(left, right) => {
                out.push_str("\\left");
                add(out, left);
                let mut part = String::new();
                inner(0, place, &mut part);
                out.push_str(if part.is_empty() { "" } else { " " });
                out.push_str(&part);
                out.push_str("\\right");
                add(out, right);
            }
            Face::Table(name, wide) => {
                out.push_str(&format!("\\begin{{{name}}}"));
                for child in 0..atom.rows.len() {
                    out.push_str(match child {
                        0 => " ",
                        _ if child % wide == 0 => " \\\\ ",
                        _ => " & ",
                    });
                    inner(child, place, out);
                }
                out.push_str(&format!(" \\end{{{name}}}"));
            }
        }
    }
}
