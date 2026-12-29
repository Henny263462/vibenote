use super::fold::{fold, forms};
use super::when::{Days, days};
use jiff::civil::Date;
use regex::{Regex, RegexBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Has {
    Image,
    Pdf,
    File,
    Ink,
    Formula,
    Table,
    Link,
    Task,
    Code,
    Chart,
    Sound,
}

#[derive(Clone, Debug)]
pub enum Term {
    Word(Vec<String>),
    Line(Vec<Vec<String>>),
    Title(Vec<String>),
    Tag(String),
    Path(String),
    Has(Has),
    Open,
    Done,
    Created(Days),
    Changed(Days),
    Pattern(Regex),
}

#[derive(Clone, Debug, Default)]
pub struct Query {
    pub groups: Vec<Vec<(bool, Term)>>,
}

const PARTS: &[(&str, &str)] = &[
    ("tag:", "tag"),
    ("title:", "title"),
    ("titel:", "title"),
    ("path:", "path"),
    ("folder:", "path"),
    ("pfad:", "path"),
    ("ordner:", "path"),
    ("line:", "line"),
    ("zeile:", "line"),
    ("has:", "has"),
    ("hat:", "has"),
    ("mit:", "has"),
    ("is:", "is"),
    ("ist:", "is"),
    ("task:", "is"),
    ("aufgabe:", "is"),
    ("created:", "created"),
    ("erstellt:", "created"),
    ("changed:", "changed"),
    ("geändert:", "changed"),
    ("geaendert:", "changed"),
];

const THINGS: &[(&[&str], Has)] = &[
    (&["image", "picture", "photo", "bild", "foto"], Has::Image),
    (&["pdf"], Has::Pdf),
    (&["file", "attachment", "datei", "anhang"], Has::File),
    (&["ink", "drawing", "zeichnung", "stift", "handschrift"], Has::Ink),
    (&["formula", "math", "formel", "mathe"], Has::Formula),
    (&["table", "tabelle"], Has::Table),
    (&["link", "verweis"], Has::Link),
    (&["task", "todo", "aufgabe"], Has::Task),
    (&["code"], Has::Code),
    (&["audio", "sound", "recording", "ton", "aufnahme"], Has::Sound),
    (&["chart", "diagram", "diagramm"], Has::Chart),
];

fn split(query: &str) -> Vec<(String, bool)> {
    let mut words = Vec::new();
    let (mut word, mut quoted, mut kept) = (String::new(), false, false);
    let mut letters = query.chars().peekable();
    while let Some(letter) = letters.next() {
        let starts = word.is_empty() || word == "-";
        match letter {
            '"' | '„' | '“' | '”' => (quoted, kept) = (!quoted, true),
            '/' if starts && !quoted && query.matches('/').count() > 1 => {
                word.push('/');
                while let Some(next) = letters.next() {
                    word.push(next);
                    if next == '/' && letters.peek().is_none_or(|after| after.is_whitespace()) {
                        break;
                    }
                }
            }
            letter if letter.is_whitespace() && !quoted => words.push((std::mem::take(&mut word), std::mem::take(&mut kept))),
            letter => word.push(letter),
        }
    }
    words.push((word, kept));
    words.retain(|(word, _)| !word.is_empty());
    words
}

fn term(word: &str, today: Date) -> Option<Term> {
    if let Some(inner) = word.strip_prefix('/').and_then(|rest| rest.strip_suffix('/')).filter(|inner| !inner.is_empty()) {
        return RegexBuilder::new(inner).case_insensitive(true).size_limit(1 << 20).build().ok().map(Term::Pattern);
    }
    if let Some(tag) = word.strip_prefix('#').filter(|tag| !tag.is_empty()) {
        return Some(Term::Tag(fold(tag)));
    }
    let lower = word.to_lowercase();
    let Some((front, part)) = PARTS.iter().find(|(front, _)| lower.starts_with(front)) else { return Some(Term::Word(forms(word))) };
    let value = lower[front.len()..].trim();
    if value.is_empty() {
        return None;
    }
    match *part {
        "tag" => Some(Term::Tag(fold(value.trim_start_matches('#')))),
        "title" => Some(Term::Title(forms(value))),
        "path" => Some(Term::Path(fold(value))),
        "line" => Some(Term::Line(value.split_whitespace().map(forms).collect())),
        "has" => THINGS.iter().find(|(names, _)| names.iter().any(|name| name.starts_with(value))).map(|(_, has)| Term::Has(*has)),
        "is" if ["open", "offen", "todo"].iter().any(|name| name.starts_with(value)) => Some(Term::Open),
        "is" if ["done", "erledigt", "fertig"].iter().any(|name| name.starts_with(value)) => Some(Term::Done),
        "created" => days(value, today).map(Term::Created),
        "changed" => days(value, today).map(Term::Changed),
        _ => None,
    }
}

impl Query {
    pub fn read(text: &str, today: Date) -> Self {
        let mut groups: Vec<Vec<(bool, Term)>> = Vec::new();
        let mut either = false;
        for (word, quoted) in split(text) {
            if !quoted && matches!(word.as_str(), "OR" | "ODER" | "|" | "||") {
                either = !groups.is_empty();
                continue;
            }
            if !quoted && matches!(word.as_str(), "AND" | "UND" | "&") {
                continue;
            }
            let (wanted, word) = match word.strip_prefix('-') {
                Some(rest) if !rest.is_empty() => (false, rest),
                _ => (true, word.as_str()),
            };
            let Some(term) = term(word, today) else { continue };
            match groups.last_mut().filter(|_| either) {
                Some(group) => group.push((wanted, term)),
                None => groups.push(vec![(wanted, term)]),
            }
            either = false;
        }
        Self { groups }
    }

    pub fn words(&self) -> impl Iterator<Item = &Vec<String>> {
        self.groups.iter().flatten().filter(|(wanted, _)| *wanted).flat_map(|(_, term)| match term {
            Term::Word(forms) | Term::Title(forms) => std::slice::from_ref(forms),
            Term::Line(words) => words.as_slice(),
            _ => &[],
        })
    }

    pub fn patterns(&self) -> Vec<Regex> {
        let found = self.groups.iter().flatten().filter_map(|(wanted, term)| match term {
            Term::Pattern(pattern) if *wanted => Some(pattern.clone()),
            _ => None,
        });
        found.collect()
    }
}
