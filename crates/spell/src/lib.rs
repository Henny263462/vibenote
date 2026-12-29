mod check;
mod decide;
mod hunspell;
mod native;
mod quotes;
mod rules;
mod shelf;
mod strips;
#[cfg(test)]
mod tests;
mod words;

pub use check::Checker;
pub use native::{home, name};
pub use quotes::typed;
pub use rules::{Rules, upper};
pub use shelf::{LIST, Listed, drop_book, have, keep};
pub use strips::{Strip, strips};

use std::collections::BTreeSet;
use std::ops::Range;

pub const NONE: &str = "none";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Word,
    Double,
    Space,
    Capital,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flaw {
    pub range: Range<usize>,
    pub kind: Kind,
    pub language: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    pub languages: Vec<String>,
    pub own: BTreeSet<String>,
    pub rules: Rules,
}

pub fn same(one: &str, two: &str) -> bool {
    one.eq_ignore_ascii_case(two)
}

pub fn short(code: &str) -> &str {
    code.split('-').next().unwrap_or(code)
}

pub fn best<'a>(codes: impl Iterator<Item = &'a str> + Clone, wanted: &str) -> Option<&'a str> {
    codes.clone().find(|code| same(code, wanted)).or_else(|| {
        let home = native::home();
        let near: Vec<&str> = codes.filter(|code| same(short(code), short(wanted))).collect();
        let usual = format!("{0}-{0}", short(wanted));
        let pick = |other: &str| near.iter().copied().find(|code| same(code, other));
        pick(&home).or_else(|| pick(&usual)).or_else(|| pick("en-US")).or_else(|| near.first().copied())
    })
}
