use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const NOTEBOOK: &str = "notebook.json";
pub const SECTION: &str = "section.json";
pub const GROUP: &str = "group.json";
pub const LAYOUT: &str = "layout.json";
pub const PRIVATE: &str = ".vibenote";
pub const INK: &str = ".ink.json";
pub const ASSETS: &str = "assets";

type Rest = Map<String, Value>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notebook {
    pub format: String,
    pub id: String,
    pub name: String,
    pub order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<PageRef>,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderMeta {
    pub format: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<PageRef>,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageRef {
    pub dir: String,
    pub level: u8,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    #[default]
    Plain,
    Grid,
    Lines,
    Dots,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub format: String,
    pub id: String,
    pub title: String,
    pub created: Timestamp,
    pub modified: Timestamp,
    pub background: Paper,
    pub items: Vec<Item>,
    #[serde(flatten)]
    pub rest: Rest,
}

impl Default for Layout {
    fn default() -> Self {
        let now = now();
        Self {
            format: "vibenote/page@1".into(),
            id: crate::ids::fresh(),
            title: String::new(),
            created: now,
            modified: now,
            background: Paper::Plain,
            items: Vec::new(),
            rest: Rest::new(),
        }
    }
}

pub fn now() -> Timestamp {
    Timestamp::from_second(Timestamp::now().as_second()).unwrap_or_default()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Image,
    Ink,
    Pdf,
    #[default]
    #[serde(other)]
    File,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub src: String,
    pub x: f32,
    pub y: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub h: Option<f32>,
    pub z: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(flatten)]
    pub rest: Rest,
}

impl Item {
    pub fn new(kind: Kind, src: impl Into<String>, x: f32, y: f32) -> Self {
        Self { id: crate::ids::fresh(), kind, src: src.into(), x, y, ..Self::default() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Nib {
    Marker,
    #[default]
    #[serde(other)]
    Pen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Line,
    Arrow,
    Rect,
    Ellipse,
    Triangle,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stroke {
    pub id: String,
    pub tool: Nib,
    pub color: String,
    pub width: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    pub points: Vec<[f32; 3]>,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ink {
    pub format: String,
    pub strokes: Vec<Stroke>,
    #[serde(flatten)]
    pub rest: Rest,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_it_does_not_know() {
        let text = r#"{"format":"blatt/page@1","id":"A","title":"T","created":"2026-12-02T20:15:00Z","modified":"2026-12-02T21:03:12Z",
            "background":"grid","neu":{"a":1},"items":[{"id":"B","kind":"text","src":"a.md","x":48,"y":24,"w":560,"z":1,"extra":true}]}"#;
        let layout: Layout = serde_json::from_str(text).unwrap();
        assert_eq!(layout.background, Paper::Grid);
        assert_eq!(layout.items[0].kind, Kind::Text);
        let back = serde_json::to_value(&layout).unwrap();
        assert_eq!(back["neu"]["a"], 1);
        assert_eq!(back["items"][0]["extra"], true);
        assert_eq!(back["format"], "blatt/page@1");
        assert_eq!(back["created"], "2026-12-02T20:15:00Z");
    }

    #[test]
    fn reads_strokes_from_blatt() {
        let text = r##"{"format":"blatt/ink@1","strokes":[{"id":"1","tool":"marker","color":"#1f2328","width":2.5,"points":[[120.5,300.0,0.5]]}]}"##;
        let ink: Ink = serde_json::from_str(text).unwrap();
        assert_eq!(ink.strokes[0].tool, Nib::Marker);
        assert_eq!(ink.strokes[0].points[0], [120.5, 300., 0.5]);
    }
}
