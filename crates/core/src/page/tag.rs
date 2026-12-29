#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tag {
    pub id: String,
    pub spot: [f32; 2],
    pub wide: Option<f32>,
    pub high: Option<f32>,
    pub class: Vec<String>,
    pub style: String,
    pub attrs: String,
}

impl Tag {
    pub fn read(line: &str) -> Option<Self> {
        let inner = line.strip_prefix("<div")?.trim_end().strip_suffix('>')?;
        if !inner.starts_with(' ') || !inner.contains("style") {
            return None;
        }
        let mut tag = Self::default();
        let (mut left, mut top) = (None, None);
        for (name, value) in attrs(inner)? {
            match name {
                "id" => tag.id = value.into(),
                "class" => tag.class = value.split_whitespace().map(String::from).collect(),
                "style" => {
                    for (key, value) in value.split(';').filter_map(|pair| pair.split_once(':')) {
                        let (key, value) = (key.trim(), value.trim());
                        let place = match key {
                            "left" => &mut left,
                            "top" => &mut top,
                            "width" => &mut tag.wide,
                            "height" => &mut tag.high,
                            _ => &mut None,
                        };
                        let known = matches!(key, "left" | "top" | "width" | "height");
                        match pixels(value).filter(|_| known) {
                            Some(value) => *place = Some(value),
                            None => join(&mut tag.style, &format!("{key}: {value}"), "; "),
                        }
                    }
                }
                _ => join(&mut tag.attrs, &format!("{name}=\"{value}\""), " "),
            }
        }
        tag.spot = [left?, top?];
        Some(tag)
    }

    pub fn write(&self) -> String {
        let mut out = format!("<div id=\"{}\"", self.id);
        if !self.class.is_empty() {
            out.push_str(&format!(" class=\"{}\"", self.class.join(" ")));
        }
        out.push_str(&format!(" style=\"left: {}px; top: {}px", self.spot[0], self.spot[1]));
        for (name, value) in [("width", self.wide), ("height", self.high)] {
            if let Some(value) = value {
                out.push_str(&format!("; {name}: {value}px"));
            }
        }
        if !self.style.is_empty() {
            out.push_str(&format!("; {}", self.style));
        }
        out.push('"');
        if !self.attrs.is_empty() {
            out.push_str(&format!(" {}", self.attrs));
        }
        out.push('>');
        out
    }
}

fn join(out: &mut String, more: &str, gap: &str) {
    if !out.is_empty() {
        out.push_str(gap);
    }
    out.push_str(more);
}

fn pixels(value: &str) -> Option<f32> {
    value.trim_end_matches("px").trim().parse::<f32>().ok().filter(|value| value.is_finite() && value.abs() < 1e7)
}

fn attrs(mut text: &str) -> Option<Vec<(&str, &str)>> {
    let mut out = Vec::new();
    loop {
        text = text.trim_start();
        if text.is_empty() {
            return Some(out);
        }
        let (name, rest) = text.split_once('=')?;
        let quote = rest.chars().next().filter(|letter| matches!(letter, '"' | '\''))?;
        let (value, rest) = rest[1..].split_once(quote)?;
        out.push((name.trim(), value));
        text = rest;
    }
}
