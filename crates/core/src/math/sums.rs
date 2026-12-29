use super::{Atom, Face};

pub fn plain(row: &[Atom]) -> Option<String> {
    let mut out = String::new();
    for atom in row {
        let inner = |child: usize| plain(&atom.rows[child]).filter(|text| !text.is_empty());
        match &atom.face {
            Face::Sign(text) => out += &sign(text)?,
            Face::Fraction => out += &format!("(({})/({}))", inner(0)?, inner(1)?),
            Face::Root => out += &format!("sqrt({})", inner(0)?),
            Face::Grade => out += &format!("root({};{})", inner(0)?, inner(1)?),
            Face::Up if atom.rows[0].first().is_some_and(|first| first.is("\\circ")) => out.push('°'),
            Face::Up => out += &format!("^({})", inner(0)?),
            Face::Fence(left, _) if left == "|" => out += &format!("abs({})", inner(0)?),
            Face::Fence(..) => out += &format!("({})", inner(0)?),
            _ => return None,
        }
    }
    Some(out)
}

fn sign(text: &str) -> Option<String> {
    let Some(name) = text.strip_prefix('\\') else { return Some(if text == "{,}" { ",".into() } else { text.into() }) };
    Some(match name {
        "cdot" | "times" => "*".into(),
        "div" => "/".into(),
        "%" => "%".into(),
        "pi" | "sin" | "cos" | "tan" | "arcsin" | "arccos" | "arctan" | "sinh" | "cosh" | "tanh" | "ln" | "log" | "lg" | "exp" => format!(" {name} "),
        _ => return None,
    })
}
