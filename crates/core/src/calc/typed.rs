use super::{Done, Fault, Scope, Spot, Value, number_of, parse, show};
use std::collections::HashMap;

struct Known(HashMap<String, f64>);

impl Scope for Known {
    fn name(&self, name: &str) -> Option<Value> {
        self.0.get(name).map(|number| Value::Number(*number))
    }

    fn cell(&self, spot: Spot) -> Done {
        self.name(&spot.to_string().to_lowercase()).ok_or(Fault::Name)
    }
}

pub fn answer(text: &str, at: usize) -> Option<String> {
    let start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let line = text[start..at].strip_suffix('=')?;
    if line.matches('`').count() % 2 == 1 || line.matches('$').count() % 2 == 1 || line.ends_with(['=', '<', '>', '!', ':']) {
        return None;
    }
    let content = crate::markdown::lines(line).first().map_or(0, |line| line.content);
    let line = &line[content..];
    let part = &line[line.rfind(['=', '|']).map_or(0, |index| index + 1)..];
    let known = Known(learned(&text[..start]));
    let (number, source) = starts(part).find_map(|from| Some((worked(&part[from..], &known)?, &part[from..])))?;
    let bytes = source.as_bytes();
    let comma = bytes.windows(3).any(|three| three[1] == b',' && three[0].is_ascii_digit() && three[2].is_ascii_digit());
    let comma = comma || vibenote_lang::code() == "de" && !source.contains('.');
    let coin = if source.contains('€') { " €" } else { "" };
    Some(show(number, comma) + coin)
}

fn worked(text: &str, known: &Known) -> Option<f64> {
    let node = parse(text).ok().filter(|node| node.is_work())?;
    match node.run(known).ok()? {
        Value::Number(number) => Some(number),
        _ => None,
    }
}

fn starts(part: &str) -> impl Iterator<Item = usize> {
    let joins = |letter: char| "+-*/·×÷^:<>&−(,;".contains(letter);
    part.char_indices()
        .filter(move |(index, letter)| {
            let before = &part[..*index];
            let fresh = before.is_empty() || before.ends_with(|last: char| last.is_whitespace() || last == ':');
            let alone = before.trim_end().is_empty();
            let after = part[*index..].chars().nth(1);
            let leads = !joins(*letter) || *letter == '(' || alone || *letter == '-' && after.is_some_and(|next| next.is_ascii_digit());
            let free = before.trim_end().chars().next_back().is_none_or(|last| last == ':' || !joins(last));
            !letter.is_whitespace() && fresh && leads && free
        })
        .map(|(index, _)| index)
}

fn learned(text: &str) -> HashMap<String, f64> {
    let mut known = Known(HashMap::new());
    for line in text.lines().filter(|line| line.contains('=')) {
        let line = line.trim_start().trim_start_matches(['-', '*', '>', ' ']);
        let Some((name, rest)) = line.split_once('=') else { continue };
        let name = name.trim().to_lowercase();
        let named = name.chars().count() < 24
            && name.starts_with(char::is_alphabetic)
            && name.chars().all(|letter| letter.is_alphanumeric() || letter == '_');
        if !named || super::known(&name).is_some() {
            continue;
        }
        let last = rest.rsplit('=').next().unwrap_or(rest).trim();
        let found = number_of(last).or_else(|| match parse(last).ok()?.run(&known).ok()? {
            Value::Number(number) => Some(number),
            _ => None,
        });
        found.map(|number| known.0.insert(name, number));
    }
    known.0
}
