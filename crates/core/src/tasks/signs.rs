use super::{Every, Plan};
use jiff::civil::{Date, DateTime, Time};
use std::ops::Range;

const DUE: &[char] = &['📅', '📆', '🗓'];
const BELL: char = '⏰';
const EVERY: char = '🔁';
const HIGH: &[(char, i8)] = &[('🔺', 3), ('⏫', 2), ('🔼', 1), ('🔽', -1), ('⏬', -2)];
const OTHERS: &[char] = &['✅', '➕', '🛫', '⏳', '❌', '🆔', '⛔'];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Due(Date),
    Bell(DateTime),
    Clock(Time),
    Every(Every),
    High(i8),
    Done(Date),
}

fn day(text: &str) -> Option<(Date, usize)> {
    let front = text.len() - text.trim_start().len();
    let day = text.get(front..front + 10)?.parse().ok()?;
    Some((day, front + 10))
}

fn time(text: &str) -> Option<(Time, usize)> {
    let front = text.len() - text.trim_start().len();
    let rest = &text[front..];
    let length = rest.bytes().take_while(|byte| byte.is_ascii_digit() || *byte == b':').count();
    let (hour, minute) = rest[..length].split_once(':')?;
    let time = Time::new(hour.parse().ok()?, minute.get(..2)?.parse().ok()?, 0, 0).ok()?;
    Some((time, front + length))
}

fn is_sign(letter: char) -> bool {
    DUE.contains(&letter) || letter == BELL || letter == EVERY || OTHERS.contains(&letter) || HIGH.iter().any(|(sign, _)| *sign == letter)
}

fn every(text: &str) -> Option<(Every, usize)> {
    let end = text.find(|letter| is_sign(letter) || letter == '#').unwrap_or(text.len());
    let own = &text[..end];
    let mut words = own.split_whitespace();
    if words.next()? != "every" {
        return None;
    }
    let mut word = words.next()?;
    let mut count = 1;
    if let Ok(number) = word.parse::<i64>() {
        (count, word) = (number.clamp(1, 1000), words.next()?);
    }
    if words.next().is_some_and(|next| ["on", "when", "at"].contains(&next)) {
        return None;
    }
    let every = match word.trim_end_matches('s') {
        "day" => Every::Day(count),
        "week" => Every::Week(count),
        "month" => Every::Month(count),
        "year" => Every::Year(count),
        "weekday" => Every::Workday,
        _ => return None,
    };
    Some((every, word.as_ptr() as usize + word.len() - text.as_ptr() as usize))
}

pub fn signs(text: &str) -> Vec<(Range<usize>, Sign)> {
    let mut out: Vec<(Range<usize>, Sign)> = Vec::new();
    for (at, letter) in text.char_indices().filter(|(_, letter)| !letter.is_ascii()) {
        if !is_sign(letter) || out.last().is_some_and(|(range, _)| at < range.end) {
            continue;
        }
        let mut from = at + letter.len_utf8();
        if text[from..].starts_with('\u{fe0f}') {
            from += '\u{fe0f}'.len_utf8();
        }
        let rest = &text[from..];
        let found = match letter {
            _ if DUE.contains(&letter) => day(rest).map(|(day, length)| (Sign::Due(day), length)),
            '✅' => day(rest).map(|(day, length)| (Sign::Done(day), length)),
            BELL => match day(rest) {
                Some((day, length)) => time(&rest[length..]).map(|(time, more)| (Sign::Bell(day.to_datetime(time)), length + more)),
                None => time(rest).map(|(time, length)| (Sign::Clock(time), length)),
            },
            EVERY => every(rest).map(|(every, length)| (Sign::Every(every), length)),
            _ => HIGH.iter().find(|(sign, _)| *sign == letter).map(|(_, high)| (Sign::High(*high), 0)),
        };
        out.extend(found.map(|(sign, length)| (at..from + length, sign)));
    }
    out
}

pub fn plan_of(text: &str) -> Plan {
    let (mut plan, mut clock) = (Plan::default(), None);
    for (_, sign) in signs(text) {
        match sign {
            Sign::Due(day) => plan.due = plan.due.or(Some(day)),
            Sign::Bell(when) => plan.bell = plan.bell.or(Some(when)),
            Sign::Clock(time) => clock = Some(time),
            Sign::Every(every) => plan.every = Some(every),
            Sign::High(high) => plan.high = high,
            Sign::Done(_) => {}
        }
    }
    plan.bell = plan.bell.or_else(|| Some(plan.due?.to_datetime(clock?)));
    plan
}

fn strip(text: &str, gone: impl Fn(&Sign) -> bool) -> String {
    let (mut out, mut from) = (String::new(), 0);
    for (range, _) in signs(text).into_iter().filter(|(_, sign)| gone(sign)) {
        out.push_str(text[from..range.start].trim_end_matches(' '));
        from = range.end;
    }
    out.push_str(&text[from..]);
    out.trim_end().to_string()
}

pub fn clean(text: &str) -> String {
    strip(text, |_| true).trim().to_string()
}

pub fn write(text: &str, plan: &Plan) -> String {
    let mut out = strip(text, |sign| !matches!(sign, Sign::Done(_)));
    let mut add = |sign: char, rest: String| {
        out.push(' ');
        out.push(sign);
        out.extend((!rest.is_empty()).then(|| format!(" {rest}")));
    };
    if let Some((sign, _)) = HIGH.iter().find(|(_, high)| *high == plan.high) {
        add(*sign, String::new());
    }
    if let Some(every) = plan.every {
        let name = |count: i64, unit: &str| if count == 1 { format!("every {unit}") } else { format!("every {count} {unit}s") };
        add(
            EVERY,
            match every {
                Every::Day(count) => name(count, "day"),
                Every::Week(count) => name(count, "week"),
                Every::Month(count) => name(count, "month"),
                Every::Year(count) => name(count, "year"),
                Every::Workday => "every weekday".into(),
            },
        );
    }
    if let Some(due) = plan.due {
        add(DUE[0], due.to_string());
    }
    if let Some(bell) = plan.bell {
        add(BELL, bell.strftime("%Y-%m-%d %H:%M").to_string());
    }
    out
}
