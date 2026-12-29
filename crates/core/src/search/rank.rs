use super::body::{Body, Look, count, excerpt};
use super::fold::{far, fold};
use super::{Found, Has, Hit, Papers, Query, Shown, Term};
use crate::index::{Index, Note};
use jiff::civil::Date;
use jiff::{Timestamp, tz::TimeZone};
use std::collections::HashSet;
use std::time::SystemTime;

const LINES: usize = 3;

struct Thing<'a> {
    path: &'a str,
    title: &'a str,
    note: Option<&'a Note>,
    body: &'a Body,
    changed: Option<SystemTime>,
    name: String,
    names: Vec<String>,
    heads: String,
}

struct Match<'a> {
    thing: Thing<'a>,
    fixed: f32,
    often: Vec<f32>,
}

pub fn search(index: &Index, papers: &Papers, text: &str, most: usize) -> Found {
    let today = crate::now().date();
    let mut query = Query::read(text, today);
    if query.groups.is_empty() || query.groups.iter().flatten().all(|(wanted, _)| !wanted) {
        return Found::default();
    }
    let notes = index.notes.values().map(|note| Thing::note(note));
    let files = papers.iter().map(|(path, paper)| {
        let title = crate::vault::split(path).1;
        Thing { path, title, note: None, body: &paper.body, changed: paper.changed, name: fold(title), names: Vec::new(), heads: String::new() }
    });
    let mut things: Vec<Thing> = notes.chain(files).collect();
    let near = mend(&mut query, &things);
    let zone = crate::zone();
    let total = things.len() as f32;
    let words: Vec<&Vec<String>> =
        query.groups.iter().flatten().filter_map(|(_, term)| if let Term::Word(forms) = term { Some(forms) } else { None }).collect();
    let mut known = vec![0_f32; words.len()];
    let mut matches = Vec::new();
    for thing in things.drain(..) {
        let often: Vec<f32> = words.iter().map(|forms| count(&thing.body.fold, forms)).collect();
        often.iter().zip(&mut known).for_each(|(often, known)| *known += (*often > 0.) as u8 as f32);
        if let Some(fixed) = thing.judge(&query, &often, &zone) {
            matches.push(Match { thing, fixed, often });
        }
    }
    let rare: Vec<f32> = known.iter().map(|known| ((total + 1.) / (known + 0.5)).ln().max(0.3)).collect();
    let mut scored: Vec<(f32, Match)> = matches.into_iter().map(|one| (one.score(&rare), one)).collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| crate::names::natural(a.1.thing.title, b.1.thing.title)));
    let all = scored.len();
    let hits = scored.into_iter().take(most).map(|(score, one)| one.thing.hit(&query, score, index)).collect();
    Found { hits, all, near }
}

fn mend(query: &mut Query, things: &[Thing]) -> Vec<(String, String)> {
    let mut near = Vec::new();
    let mut known: Option<HashSet<&str>> = None;
    for (wanted, term) in query.groups.iter_mut().flatten() {
        let (true, Term::Word(forms) | Term::Title(forms)) = (*wanted, term) else { continue };
        let long = forms[0].chars().count();
        let there = |thing: &Thing| forms.iter().any(|form| thing.body.fold.contains(form.as_str()) || thing.name.contains(form.as_str()));
        if long < 4 || forms[0].contains(char::is_whitespace) || things.iter().any(there) {
            continue;
        }
        let known = known.get_or_insert_with(|| {
            let texts = things.iter().flat_map(|thing| [thing.body.fold.as_str(), thing.name.as_str()]);
            texts.flat_map(|text| text.split(|letter: char| !letter.is_alphanumeric())).filter(|word| word.len() > 3).collect()
        });
        let (wish, most): (Vec<char>, _) = (forms[0].chars().collect(), if long > 7 { 2 } else { 1 });
        let gap = |word: &&&str| {
            let letters: Vec<char> = word.chars().collect();
            let whole = far(&wish, &letters, most);
            let front = if letters.len() > long { far(&wish, &letters[..long], most) } else { whole };
            whole.min(front)
        };
        let mut found: Vec<(usize, &str)> = known.iter().map(|word| (gap(&word), *word)).filter(|(gap, _)| *gap <= most).collect();
        found.sort_by_key(|(gap, word)| (*gap, word.chars().count().abs_diff(long), *word));
        let Some((least, best)) = found.first().copied() else { continue };
        near.push((forms[0].clone(), best.to_string()));
        *forms = found.into_iter().filter(|(gap, _)| *gap == least).take(6).map(|(_, word)| word.to_string()).collect();
    }
    near
}

impl<'a> Thing<'a> {
    fn note(note: &'a Note) -> Self {
        let heads = note.titles.iter().map(|title| fold(&title.text)).collect::<Vec<_>>().join("\n");
        let names = note.aliases.iter().map(|name| fold(name)).collect();
        Self {
            path: &note.path,
            title: &note.title,
            note: Some(note),
            body: &note.body,
            changed: note.changed,
            name: fold(&note.title),
            names,
            heads,
        }
    }

    fn named(&self, forms: &[String]) -> f32 {
        let one = |name: &str, form: &str| match name.find(form) {
            None => 0.,
            Some(0) if name.len() == form.len() => 120.,
            Some(0) => 60. + 30. * form.len() as f32 / name.len() as f32,
            Some(at) if name[..at].chars().next_back().is_some_and(|letter| !letter.is_alphanumeric()) => 45.,
            Some(_) => 25.,
        };
        let names = std::iter::once(&self.name).chain(&self.names);
        names.flat_map(|name| forms.iter().map(move |form| one(name, form))).fold(0., f32::max)
    }

    fn judge(&self, query: &Query, often: &[f32], zone: &TimeZone) -> Option<f32> {
        let (mut sum, mut at) = (0., 0);
        for group in &query.groups {
            let mut best = None;
            for (wanted, term) in group {
                let found = self.meets(term, often, &mut at, zone);
                let points = if *wanted { found } else { found.is_none().then_some(0.) };
                best = best.max_by(points);
            }
            sum += best?;
        }
        Some(sum)
    }

    fn meets(&self, term: &Term, often: &[f32], at: &mut usize, zone: &TimeZone) -> Option<f32> {
        let yes = |yes: bool| yes.then_some(4.);
        let within = |time: Option<Timestamp>, days: &(Date, Date)| {
            let day = time.map(|time| time.to_zoned(zone.clone()).date());
            yes(day.is_some_and(|day| days.0 <= day && day <= days.1))
        };
        let changed = || Timestamp::try_from(self.changed?).ok();
        match term {
            Term::Word(forms) => {
                *at += 1;
                let head = if count(&self.heads, forms) > 0. { 18. } else { 0. };
                let tag = if self.tags().any(|tag| forms.iter().any(|form| tag.contains(form.as_str()))) { 15. } else { 0. };
                let points = self.named(forms) + head + tag;
                (points > 0. || often[*at - 1] > 0.).then_some(points)
            }
            Term::Title(forms) => Some(self.named(forms)).filter(|points| *points > 0.),
            Term::Line(words) => yes(self.body.fold.lines().any(|line| words.iter().all(|forms| count(line, forms) > 0.))),
            Term::Tag(tag) => {
                yes(self.tags().any(|known| known.strip_prefix(tag.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))))
            }
            Term::Path(path) => yes(fold(self.path).contains(path.as_str())),
            Term::Has(has) => yes(match self.note {
                Some(note) => note.has.contains(has),
                None => {
                    *has == Has::File || *has == Has::Pdf && self.name.ends_with(".pdf") || *has == Has::Sound && crate::marks::is_sound(&self.name)
                }
            }),
            Term::Open => yes(self.body.rows.iter().any(|row| row.look == Look::Open)),
            Term::Done => yes(self.body.rows.iter().any(|row| row.look == Look::Done)),
            Term::Created(days) => within(self.note.and_then(|note| note.created), days),
            Term::Changed(days) => within(changed(), days),
            Term::Pattern(pattern) => yes(pattern.is_match(self.title) || self.body.rows.iter().any(|row| pattern.is_match(&row.text))),
        }
    }

    fn tags(&self) -> impl Iterator<Item = String> {
        self.note.into_iter().flat_map(|note| &note.tags).map(|tag| fold(tag))
    }

    fn hit(&self, query: &Query, score: f32, index: &Index) -> Hit {
        let (words, patterns) = (query.words().collect::<Vec<_>>(), query.patterns());
        let looks: Vec<Look> = query
            .groups
            .iter()
            .flatten()
            .filter_map(|(wanted, term)| match term {
                Term::Open if *wanted => Some(Look::Open),
                Term::Done if *wanted => Some(Look::Done),
                _ => None,
            })
            .collect();
        let worth = |(row, fold): &(&super::Row, &str)| {
            let words = words.iter().filter(|forms| forms.iter().any(|form| fold.contains(form.as_str()))).count();
            let others = patterns.iter().filter(|pattern| pattern.is_match(&row.text)).count() + looks.contains(&row.look) as usize;
            words + others
        };
        let mut found: Vec<(usize, usize)> = self.body.lines().map(|line| worth(&line)).enumerate().filter(|(_, worth)| *worth > 0).collect();
        let count = found.len();
        found.sort_by_key(|(at, worth)| (std::cmp::Reverse(*worth), *at));
        found.truncate(LINES);
        found.sort();
        let more = count - found.len();
        if found.is_empty() && !self.body.rows.is_empty() {
            found.push((0, 0));
        }
        let forms: Vec<String> = words.iter().flat_map(|forms| forms.iter().cloned()).collect();
        let lines = found.into_iter().map(|(at, _)| {
            let row = &self.body.rows[at];
            let (text, marks) = excerpt(&row.text, &forms, &patterns);
            let src = self.note.map(|note| note.parts[row.part].src.clone()).unwrap_or_default();
            Shown { src, offset: row.offset, text, marks }
        });
        let file = self.note.is_none();
        let home = if file { index.home(self.path) } else { None };
        Hit { path: self.path.into(), title: self.title.into(), file, home, lines: lines.collect(), more, score }
    }
}

trait Best {
    fn max_by(self, other: Self) -> Self;
}

impl Best for Option<f32> {
    fn max_by(self, other: Self) -> Self {
        match (self, other) {
            (Some(one), Some(two)) => Some(one.max(two)),
            (one, two) => one.or(two),
        }
    }
}

impl Match<'_> {
    fn score(&self, rare: &[f32]) -> f32 {
        let body: f32 = self.often.iter().zip(rare).map(|(often, rare)| 8. * rare * often / (often + 1.5)).sum();
        let age = self.thing.changed.and_then(|changed| changed.elapsed().ok()).map_or(400., |age| age.as_secs_f32() / 86_400.);
        let sum = self.fixed + body + 6. * (-age / 30.).exp();
        if self.thing.note.is_none() { sum * 0.7 } else { sum }
    }
}
