#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Columns,
    Bars,
    Line,
    Area,
    Pie,
    Donut,
    Scatter,
    Radar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trait {
    Stacked,
    Smooth,
    Labels,
    Points,
    Sharp,
    Plain,
    Bare,
}

pub const KINDS: &[(Kind, &str, &str, &str)] = &[
    (Kind::Columns, "columns", "Columns", "column säulen säulendiagramm"),
    (Kind::Bars, "bars", "Bars", "bar balken balkendiagramm"),
    (Kind::Line, "line", "Line", "lines linie linien liniendiagramm"),
    (Kind::Area, "area", "Area", "fläche flächen flächendiagramm"),
    (Kind::Pie, "pie", "Pie", "kreis torte kreisdiagramm"),
    (Kind::Donut, "donut", "Donut", "doughnut ring"),
    (Kind::Scatter, "scatter", "Scatter", "xy punktwolke streudiagramm"),
    (Kind::Radar, "radar", "Radar", "netz spider netzdiagramm"),
];

const TRAITS: &[(Trait, &str, &str)] = &[
    (Trait::Stacked, "stacked", "gestapelt"),
    (Trait::Smooth, "smooth", "glatt"),
    (Trait::Labels, "labels", "werte"),
    (Trait::Points, "points", "punkte"),
    (Trait::Sharp, "sharp", "eckig"),
    (Trait::Plain, "no legend", "ohne legende"),
    (Trait::Bare, "no grid", "ohne gitter"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub kind: Kind,
    pub title: String,
    pub table: String,
    pub x: String,
    pub y: Vec<String>,
    pub traits: Vec<Trait>,
    pub palette: String,
    pub height: Option<f32>,
    pub rest: Vec<String>,
    pub data: String,
}

impl Kind {
    pub fn read(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        KINDS.iter().find(|kind| kind.1 == name || kind.3.split(' ').any(|other| other == name)).map(|kind| kind.0)
    }

    pub fn key(self) -> &'static str {
        KINDS.iter().find(|kind| kind.0 == self).map_or("", |kind| kind.1)
    }

    pub fn is_round(self) -> bool {
        matches!(self, Self::Pie | Self::Donut)
    }
}

impl Plan {
    pub fn read(text: &str) -> Self {
        let mut plan = Self::default();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let (key, value) = line.split_once(':').map_or((line, ""), |(key, value)| (key, value.trim()));
            match key.trim().to_lowercase().as_str() {
                "type" | "typ" if Kind::read(value).is_some() => plan.kind = Kind::read(value).unwrap_or_default(),
                "title" | "titel" => plan.title = value.into(),
                "table" | "tabelle" => plan.table = value.into(),
                "x" => plan.x = value.into(),
                "y" => plan.y = names(value),
                "palette" | "farben" => plan.palette = value.to_lowercase(),
                "height" | "höhe" => plan.height = value.parse().ok().filter(|high| (80. ..=2000.).contains(high)),
                "style" | "stil" => plan.traits = names(value).iter().filter_map(|name| read_trait(name)).collect(),
                "data" | "daten" => {
                    plan.data = lines.by_ref().collect::<Vec<_>>().join("\n");
                }
                "" if value.is_empty() => {}
                _ => plan.rest.push(line.into()),
            }
        }
        plan
    }

    pub fn write(&self) -> String {
        let mut out = vec![format!("type: {}", self.kind.key())];
        let traits: Vec<&str> = TRAITS.iter().filter(|entry| self.has(entry.0)).map(|entry| entry.1).collect();
        let y: Vec<String> = self.y.iter().map(|name| if name.contains(',') { format!("\"{name}\"") } else { name.clone() }).collect();
        let parts =
            [("title", self.title.clone()), ("table", self.table.clone()), ("x", self.x.clone()), ("y", y.join(", ")), ("style", traits.join(", "))];
        out.extend(parts.into_iter().filter(|part| !part.1.is_empty()).map(|(key, value)| format!("{key}: {value}")));
        if !self.palette.is_empty() {
            out.push(format!("palette: {}", self.palette));
        }
        out.extend(self.height.map(|high| format!("height: {high}")));
        out.extend(self.rest.iter().cloned());
        if !self.data.is_empty() {
            out.push(format!("data:\n{}", self.data));
        }
        out.join("\n")
    }

    pub fn has(&self, one: Trait) -> bool {
        self.traits.contains(&one)
    }

    pub fn flip(&mut self, one: Trait) {
        if self.has(one) {
            self.traits.retain(|other| *other != one);
        } else {
            self.traits.push(one);
        }
    }
}

fn read_trait(name: &str) -> Option<Trait> {
    let name = name.to_lowercase();
    TRAITS.iter().find(|entry| entry.1 == name || entry.2 == name).map(|entry| entry.0)
}

fn names(text: &str) -> Vec<String> {
    let (mut out, mut quoted) = (vec![String::new()], false);
    for letter in text.chars() {
        match letter {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            _ => out.last_mut().expect("name").push(letter),
        }
    }
    out.into_iter().map(|name| name.trim().to_string()).filter(|name| !name.is_empty()).collect()
}
