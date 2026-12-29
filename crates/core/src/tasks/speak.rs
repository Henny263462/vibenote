use super::Plan;
use crate::templates::{DAYS, MONTHS};
use jiff::ToSpan;
use jiff::civil::{Date, DateTime, Time};
use vibenote_lang::every;

fn is(word: &str, name: &'static str) -> bool {
    every(name).any(|own| own.to_lowercase() == word)
}

fn number(text: &str) -> Option<i8> {
    (text.len() <= 2).then(|| text.parse().ok()).flatten()
}

fn date(word: &str, today: Date) -> Option<Date> {
    if let Ok(day) = word.parse() {
        return Some(day);
    }
    let mut parts = word.split('.');
    let (day, month, year) = (number(parts.next()?)?, number(parts.next()?)?, parts.next()?);
    near(day, month, year.parse().ok().map(|year: i16| if year < 100 { year + 2000 } else { year }), today)
}

fn near(day: i8, month: i8, year: Option<i16>, today: Date) -> Option<Date> {
    let found = Date::new(year.unwrap_or(today.year()), month, day).ok()?;
    if year.is_none() && found < today { Date::new(today.year() + 1, month, day).ok() } else { Some(found) }
}

fn day(word: &str, today: Date) -> Option<Date> {
    let on = |by: i64| today.checked_add(by.days()).ok();
    for (name, by) in [("Today", 0), ("Tomorrow", 1), ("The day after tomorrow", 2)] {
        if is(word, name) {
            return on(by);
        }
    }
    if let Some(index) = DAYS.iter().position(|name| is(word, name)) {
        let by = (index as i64 - today.weekday().to_monday_zero_offset() as i64).rem_euclid(7);
        return on(if by == 0 { 7 } else { by });
    }
    date(word, today)
}

fn time(word: &str) -> Option<Time> {
    let (hour, minute) = word.split_once(':')?;
    Time::new(number(hour)?, number(minute).filter(|_| minute.len() == 2)?, 0, 0).ok()
}

pub fn speak(text: &str, now: DateTime) -> (String, Plan) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let lower: Vec<String> = words.iter().map(|word| word.trim_end_matches([',', ';']).to_lowercase()).collect();
    let (mut due, mut clock) = (None, None);
    let mut used = vec![false; words.len()];
    for (index, word) in lower.iter().enumerate() {
        let next = lower.get(index + 1).map(String::as_str).unwrap_or("");
        if due.is_none() {
            let month = || MONTHS.iter().position(|name| is(next, name)).map(|month| month as i8 + 1);
            let long = number(word.trim_end_matches('.')).and_then(|day| near(day, month()?, None, now.date()));
            due = long.or_else(|| day(word, now.date()));
            if due.is_some() {
                used[index] = true;
                used[index + usize::from(long.is_some())] = true;
            }
        }
        if clock.is_none() && !used[index] {
            let oclock = next == "uhr";
            clock = time(word).or_else(|| oclock.then(|| Time::new(number(word)?, 0, 0, 0).ok()).flatten());
            if clock.is_some() {
                used[index] = true;
                if oclock {
                    used[index + 1] = true;
                }
            }
        }
    }
    let first = used.iter().position(|used| *used).unwrap_or(0);
    if first > 0 && ["am", "um", "bis", "on", "at", "by"].contains(&lower[first - 1].as_str()) {
        used[first - 1] = true;
    }
    for index in 1..used.len() {
        used[index] |= ["um", "at"].contains(&lower[index].as_str()) && used[index - 1] && used.get(index + 1).is_some_and(|used| *used);
    }
    if used.iter().all(|used| *used) {
        return (text.trim().into(), Plan::default());
    }
    let own: Vec<&str> = words.iter().zip(&used).filter(|(_, used)| !**used).map(|(word, _)| *word).collect();
    if let (None, Some(clock)) = (due, clock) {
        due = if clock > now.time() { Some(now.date()) } else { now.date().tomorrow().ok() };
    }
    let bell = due.zip(clock).map(|(due, clock)| due.to_datetime(clock));
    (own.join(" "), Plan { due, bell, ..Plan::default() })
}
