use jiff::ToSpan;
use jiff::civil::{Date, date};

pub type Days = (Date, Date);

pub fn days(text: &str, today: Date) -> Option<Days> {
    if let Some((from, to)) = text.split_once("..") {
        let from = if from.is_empty() { Date::MIN } else { days(from, today)?.0 };
        let to = if to.is_empty() { Date::MAX } else { days(to, today)?.1 };
        return Some((from, to));
    }
    if let Some(rest) = text.strip_prefix('>') {
        return Some((days(rest.trim_start_matches('='), today)?.0, Date::MAX));
    }
    if let Some(rest) = text.strip_prefix('<') {
        return Some((Date::MIN, days(rest.trim_start_matches('='), today)?.0.checked_sub(1.day()).ok()?));
    }
    let since = |count: i64| today.checked_sub(count.days()).ok().map(|from| (from, today));
    match text {
        "today" | "heute" => return since(0),
        "yesterday" | "gestern" => return since(1).map(|(from, _)| (from, from)),
        "week" | "woche" => return since(7),
        "month" | "monat" => return since(31),
        "year" | "jahr" => return since(366),
        _ => {}
    }
    if let Some(count) = text.strip_suffix(['d', 't']) {
        return since(count.parse().ok().filter(|count| (0..100_000).contains(count))?);
    }
    let parts: Vec<&str> = text.trim_end_matches(['.', '-']).split(['.', '-']).collect();
    let numbers: Vec<i16> = parts.iter().map(|part| part.parse().ok()).collect::<Option<_>>()?;
    let day = |year: i16, month: i16, day: i16| Date::new(year, month.try_into().ok()?, day.try_into().ok()?).ok().map(|day| (day, day));
    let month = |year: i16, month: i16| Date::new(year, month.try_into().ok()?, 1).ok().map(|first| (first, first.last_of_month()));
    match (numbers.as_slice(), text.contains('.')) {
        ([a, b, year], true) => day(if *year < 100 { *year + 2000 } else { *year }, *b, *a),
        ([a, b], true) if *b > 31 => month(*b, *a),
        ([a, b], true) => day(today.year(), *b, *a),
        ([year, b, c], false) => day(*year, *b, *c),
        ([year, b], false) => month(*year, *b),
        ([year], _) if parts[0].len() == 4 => Some((date(*year, 1, 1), date(*year, 12, 31))),
        _ => None,
    }
}
