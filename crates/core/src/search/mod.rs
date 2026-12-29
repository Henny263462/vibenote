mod body;
mod fold;
mod fuzzy;
mod query;
mod rank;
#[cfg(test)]
mod tests;
mod when;

pub use body::{Body, Look, Row};
pub use fold::fold;
pub use fuzzy::fuzzy;
pub use query::{Has, Query, Term};
pub use rank::search;

pub fn day_of(text: &str) -> Option<jiff::civil::Date> {
    text.contains(['.', '-'])
        .then(|| when::days(&text.to_lowercase(), jiff::civil::date(2000, 1, 1)))?
        .filter(|(from, to)| from == to)
        .map(|days| days.0)
}

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct Paper {
    pub stamp: u64,
    pub changed: Option<std::time::SystemTime>,
    pub body: Body,
}

pub type Papers = BTreeMap<String, Arc<Paper>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub src: String,
    pub offset: usize,
    pub text: String,
    pub marks: Vec<Range<usize>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub title: String,
    pub file: bool,
    pub home: Option<String>,
    pub lines: Vec<Shown>,
    pub more: usize,
    pub score: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub all: usize,
    pub near: Vec<(String, String)>,
}
