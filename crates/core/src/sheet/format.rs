use crate::calc::{Value, show};

fn number(format: &str) -> Option<(&str, &str, &str)> {
    let start = format.find(['#', '0'])?;
    let end = start + format[start..].find(|letter| !matches!(letter, '#' | '0' | ',' | '.')).unwrap_or(format.len() - start);
    Some((&format[..start], &format[start..end], &format[end..]))
}

pub fn places(format: &str) -> usize {
    number(format).and_then(|(_, middle, _)| middle.split_once('.')).map_or(0, |(_, after)| after.len())
}

pub fn format(format: Option<&str>, value: &Value, comma: bool) -> String {
    let (Some((front, middle, back)), Value::Number(amount)) = (format.and_then(number), value) else {
        return match value {
            Value::Number(amount) => show(*amount, comma),
            Value::Truth(truth) if comma => if *truth { "WAHR" } else { "FALSCH" }.into(),
            value => value.text(),
        };
    };
    let share = if front.contains('%') || back.contains('%') { 100. } else { 1. };
    let text = format!("{:.*}", places(middle).min(12), (amount * share).abs());
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let (group, point) = if comma { ('.', ',') } else { (',', '.') };
    let mut out = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) && middle.contains(',') {
            out.push(group);
        }
        out.push(digit);
    }
    if !rest.is_empty() {
        out.push(point);
        out.push_str(rest);
    }
    let minus = if *amount < 0. && text.contains(|digit: char| ('1'..='9').contains(&digit)) { "-" } else { "" };
    format!("{minus}{front}{out}{back}")
}

pub fn with_places(format: &str, places: usize) -> String {
    let (front, middle, back) = number(format).unwrap_or(("", "0", ""));
    let whole = middle.split('.').next().unwrap_or("0");
    let point = if places == 0 { "" } else { "." };
    format!("{front}{whole}{point}{}{back}", "0".repeat(places.min(10)))
}
