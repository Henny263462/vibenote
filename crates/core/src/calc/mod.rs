mod funcs;
mod gather;
mod show;
mod token;
mod tree;
mod typed;

pub use funcs::{NAMES, known};
pub use show::{number_of, show};
pub use tree::{Node, parse};
pub use typed::answer;

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Spot {
    pub row: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Blank,
    Number(f64),
    Text(String),
    Truth(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Syntax,
    Name,
    Divide,
    Value,
    Place,
    Loop,
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(match self {
            Self::Syntax => "#SYNTAX!",
            Self::Name => "#NAME?",
            Self::Divide => "#DIV/0!",
            Self::Value => "#VALUE!",
            Self::Place => "#REF!",
            Self::Loop => "#LOOP!",
        })
    }
}

pub fn comma() -> bool {
    vibenote_lang::code() == "de"
}

pub type Done = Result<Value, Fault>;

pub trait Scope {
    fn name(&self, name: &str) -> Option<Value>;

    fn cell(&self, spot: Spot) -> Done;
}

impl Spot {
    pub fn read(name: &str) -> Option<Self> {
        let name = name.replace('$', "");
        let letters = name.bytes().take_while(u8::is_ascii_alphabetic).count();
        let (front, digits) = name.split_at(letters);
        if !(1..=2).contains(&letters) || digits.is_empty() || digits.len() > 5 || digits.starts_with('0') {
            return None;
        }
        let column = front.bytes().fold(0, |sum, letter| sum * 26 + (letter.to_ascii_uppercase() - b'A') as usize + 1);
        Some(Self { row: digits.parse::<usize>().ok()? - 1, column: column - 1 })
    }
}

impl fmt::Display for Spot {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{}{}", column_name(self.column), self.row + 1)
    }
}

pub fn column_name(mut column: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (column % 26) as u8) as char);
        if column < 26 {
            return out;
        }
        column = column / 26 - 1;
    }
}

impl Value {
    pub fn number(&self) -> Result<f64, Fault> {
        match self {
            Self::Blank => Ok(0.),
            Self::Number(number) => Ok(*number),
            Self::Truth(truth) => Ok(*truth as u8 as f64),
            Self::Text(text) => number_of(text).ok_or(Fault::Value),
        }
    }

    pub fn truth(&self) -> Result<bool, Fault> {
        Ok(self.number()? != 0.)
    }

    pub fn text(&self) -> String {
        match self {
            Self::Blank => String::new(),
            Self::Number(number) => show(*number, vibenote_lang::code() == "de"),
            Self::Truth(truth) => if *truth { "TRUE" } else { "FALSE" }.into(),
            Self::Text(text) => text.clone(),
        }
    }
}

impl Node {
    pub fn run(&self, scope: &dyn Scope) -> Done {
        let number = |node: &Node| node.run(scope)?.number();
        Ok(Value::Number(match self {
            Self::Value(value) => return Ok(value.clone()),
            Self::Name(name) => return scope.name(name).or_else(|| constant(name)).ok_or(Fault::Name),
            Self::Cell(spot) => return scope.cell(*spot),
            Self::Area(..) => return Err(Fault::Value),
            Self::Call(name, parts) => return funcs::call(name, parts, scope),
            Self::Minus(inner) => -number(inner)?,
            Self::Percent(inner) => number(inner)? / 100.,
            Self::Pair(sign @ ('+' | '-'), left, right) => {
                let base = number(left)?;
                let by = if let Self::Percent(share) = &**right { base * number(share)? / 100. } else { number(right)? };
                if *sign == '+' { base + by } else { base - by }
            }
            Self::Pair('*', left, right) => number(left)? * number(right)?,
            Self::Pair('/', left, right) => {
                let by = number(right)?;
                if by == 0. {
                    return Err(Fault::Divide);
                }
                number(left)? / by
            }
            Self::Pair('^', left, right) => number(left)?.powf(number(right)?),
            Self::Pair('&', left, right) => return Ok(Value::Text(left.run(scope)?.text() + &right.run(scope)?.text())),
            Self::Pair(sign, left, right) => return Ok(Value::Truth(compare(*sign, &left.run(scope)?, &right.run(scope)?))),
        }))
        .and_then(|value| if matches!(value, Value::Number(number) if !number.is_finite()) { Err(Fault::Value) } else { Ok(value) })
    }

    pub fn is_work(&self) -> bool {
        match self {
            Self::Value(_) | Self::Name(_) | Self::Cell(_) | Self::Area(..) => false,
            Self::Minus(inner) => inner.is_work(),
            Self::Percent(_) | Self::Call(..) | Self::Pair(..) => true,
        }
    }

    pub fn areas(&self, found: &mut Vec<(Spot, Spot)>) {
        match self {
            Self::Cell(spot) => found.push((*spot, *spot)),
            Self::Area(from, to) => found.push((*from, *to)),
            Self::Call(_, parts) => parts.iter().for_each(|part| part.areas(found)),
            Self::Minus(inner) | Self::Percent(inner) => inner.areas(found),
            Self::Pair(_, left, right) => {
                left.areas(found);
                right.areas(found);
            }
            Self::Value(_) | Self::Name(_) => {}
        }
    }
}

fn constant(name: &str) -> Option<Value> {
    Some(match name {
        "pi" | "π" => Value::Number(std::f64::consts::PI),
        "e" => Value::Number(std::f64::consts::E),
        "tau" | "τ" => Value::Number(std::f64::consts::TAU),
        "true" | "wahr" => Value::Truth(true),
        "false" | "falsch" => Value::Truth(false),
        _ => return None,
    })
}

pub(crate) fn compare(sign: char, left: &Value, right: &Value) -> bool {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let order = match (left.number(), right.number()) {
        (Ok(left), Ok(right)) => left.partial_cmp(&right).unwrap_or(Equal),
        _ => left.text().to_lowercase().cmp(&right.text().to_lowercase()),
    };
    match sign {
        '=' => order == Equal,
        '≠' => order != Equal,
        '<' => order == Less,
        '>' => order == Greater,
        '≤' => order != Greater,
        _ => order != Less,
    }
}

#[cfg(test)]
mod tests;
