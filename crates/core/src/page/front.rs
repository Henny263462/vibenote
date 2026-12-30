use crate::model::Paper;
use jiff::{Timestamp, civil};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Front {
    pub created: Option<String>,
    pub paper: Paper,
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub width: Option<f32>,
    pub locked: bool,
    pub language: Option<String>,
}

const LINE: &str = "---";

pub fn take(text: &str) -> (Front, String) {
    let mut front = Front::default();
    let Some((inner, body)) = parts(text) else { return (front, text.into()) };
    let mut kept = String::new();
    for line in inner.lines() {
        if !front.learn(line) {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    if front == Front::default() {
        return (front, text.into());
    }
    let mut body = body;
    while let Some((inner, rest)) = parts(body).filter(|(inner, _)| !inner.is_empty()) {
        let mut next = front.clone();
        if !inner.lines().all(|line| next.learn(line)) {
            break;
        }
        (front, body) = (next, rest);
    }
    let text = if kept.trim().is_empty() { body.into() } else { format!("{LINE}\n{kept}{LINE}\n{body}") };
    (front, text)
}

fn parts(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix("---\n")?;
    if let Some(body) = rest.strip_prefix("---\n") {
        return Some(("", body));
    }
    match rest.find("\n---\n") {
        Some(end) => Some((&rest[..end], &rest[end + 5..])),
        None => rest.strip_suffix("\n---").map(|inner| (inner, "")),
    }
}

impl Front {
    fn learn(&mut self, line: &str) -> bool {
        let Some((key, value)) = line.split_once(':') else { return false };
        let value = value.trim();
        match key {
            "created" if moment(value).is_some() => self.created = Some(value.into()),
            "paper" => match value {
                "dots" => self.paper = Paper::Dots,
                "grid" => self.paper = Paper::Grid,
                "lines" => self.paper = Paper::Lines,
                _ => return false,
            },
            "width" => match value.parse() {
                Ok(width) if (100. ..10_000.).contains(&width) => self.width = Some(width),
                _ => return false,
            },
            "left" | "top" => match value.parse::<f32>() {
                Ok(spot) if spot.abs() < 1e6 => *(if key == "left" { &mut self.left } else { &mut self.top }) = Some(spot),
                _ => return false,
            },
            "locked" if value == "true" => self.locked = true,
            "lang" if is_language(value) => self.language = Some(value.into()),
            _ => return false,
        }
        true
    }

    pub fn put(&self, text: &str) -> String {
        let mut own = String::new();
        if let Some(created) = &self.created {
            own.push_str(&format!("created: {created}\n"));
        }
        let paper = match self.paper {
            Paper::Dots => "dots",
            Paper::Grid => "grid",
            Paper::Lines => "lines",
            Paper::Plain | Paper::Other => "",
        };
        if !paper.is_empty() {
            own.push_str(&format!("paper: {paper}\n"));
        }
        for (key, value) in [("left", self.left), ("top", self.top), ("width", self.width)] {
            if let Some(value) = value {
                own.push_str(&format!("{key}: {value}\n"));
            }
        }
        if self.locked {
            own.push_str("locked: true\n");
        }
        if let Some(language) = &self.language {
            own.push_str(&format!("lang: {language}\n"));
        }
        if own.is_empty() {
            return text.into();
        }
        match parts(text).filter(|(inner, _)| reads(inner)) {
            Some((inner, body)) => format!("{LINE}\n{}\n{own}{LINE}\n{body}", inner.trim_end_matches('\n')).replacen("---\n\n", "---\n", 1),
            None => format!("{LINE}\n{own}{LINE}\n{text}"),
        }
    }
}

fn is_language(value: &str) -> bool {
    let mut parts = value.split('-');
    let first = parts.next().is_some_and(|part| (2..=4).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_lowercase()));
    first && parts.all(|part| (2..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

fn reads(inner: &str) -> bool {
    inner.lines().next().is_none_or(|line| line.contains(':') || line.starts_with('#'))
}

pub fn moment(text: &str) -> Option<Timestamp> {
    let text = text.trim_matches(['"', '\'']);
    let there = |time: civil::DateTime| time.to_zoned(crate::zone()).ok().map(|time| time.timestamp());
    let whole = text.parse::<Timestamp>().ok();
    whole.or_else(|| text.parse::<civil::DateTime>().ok().and_then(there)).or_else(|| there(text.parse::<civil::Date>().ok()?.at(0, 0, 0, 0)))
}
