use crate::board::Board;
use crate::hatch::{bent, hatch, turned};
use crate::lz::unpack;
use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use vibenote_core::ink::shape;
use vibenote_core::model::{Kind, Nib, Shape, Stroke};
use vibenote_core::vault::split;
use vibenote_lang::t;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Drawing {
    elements: Vec<Element>,
    files: HashMap<String, Stored>,
    #[serde(skip)]
    links: HashMap<String, String>,
    #[serde(skip)]
    note: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stored {
    #[serde(rename = "dataURL")]
    data: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Element {
    r#type: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    angle: f32,
    is_deleted: bool,
    stroke_color: String,
    background_color: String,
    fill_style: String,
    stroke_width: Option<f32>,
    roundness: Option<serde_json::Value>,
    points: Vec<[f32; 2]>,
    pressures: Vec<f32>,
    start_arrowhead: Option<String>,
    end_arrowhead: Option<String>,
    text: String,
    font_size: Option<f32>,
    file_id: Option<String>,
    link: Option<String>,
    name: Option<String>,
}

pub fn read(text: &str) -> Result<Drawing> {
    if text.trim_start().starts_with('{') {
        return Ok(serde_json::from_str(text)?);
    }
    let fence = |kind: &str| {
        let (_, rest) = text.split_once(&format!("```{kind}\n"))?;
        Some(rest.split_once("\n```").map_or(rest, |(inner, _)| inner))
    };
    let source = match fence("compressed-json") {
        Some(packed) => unpack(packed).context(t("The drawing cannot be unpacked"))?,
        None => fence("json").context(t("There is no drawing in it"))?.to_string(),
    };
    let mut drawing: Drawing = serde_json::from_str(&source)?;
    let listed = text.lines().filter_map(|line| line.split_once(": "));
    let linked = listed.filter_map(|(id, rest)| Some((id.trim(), rest.trim().strip_prefix("[[")?.split("]]").next()?)));
    drawing.links =
        linked.filter(|(id, _)| id.len() == 40).map(|(id, link)| (id.into(), link.split(['|', '#']).next().unwrap_or(link).into())).collect();
    drawing.note = note(text);
    Ok(drawing)
}

fn note(text: &str) -> String {
    let body = text.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---\n")).map_or(text, |(_, body)| body);
    let body = ["# Excalidraw Data", "# Text Elements", "%%\n# Drawing", "# Drawing"]
        .iter()
        .fold(body, |body, mark| body.split(mark).next().unwrap_or(body));
    let lines = body.lines().filter(|line| !(line.contains("EXCALIDRAW VIEW") && line.contains("==")) && line.trim() != "%%");
    lines.collect::<Vec<_>>().join("\n").trim().trim_end_matches('#').trim().into()
}

struct Draft<'a> {
    board: Board,
    drawing: &'a Drawing,
    find: &'a dyn Fn(&str) -> Option<std::path::PathBuf>,
    shift: [f32; 2],
}

pub fn write(drawing: &Drawing, root: &Path, path: &str, find: &dyn Fn(&str) -> Option<std::path::PathBuf>) -> Result<()> {
    let live = || drawing.elements.iter().filter(|element| !element.is_deleted);
    let low = |side: usize| live().flat_map(|element| element.spots()).map(|spot| spot[side]).reduce(f32::min).unwrap_or(0.).floor();
    let bottom = live().flat_map(|element| element.spots()).map(|spot| spot[1]).reduce(f32::max).unwrap_or(0.);
    let shift = [low(0), low(1)];
    let mut draft = Draft { board: Board::new(root, path)?, drawing, find, shift };
    for element in live() {
        draft.element(element)?;
    }
    draft.board.text(&drawing.note, [0., bottom - shift[1] + 40.], 720.)?;
    draft.board.finish(split(path).1)
}

impl Element {
    fn frame(&self) -> ([f32; 2], [f32; 2]) {
        ([self.x, self.y], [self.x + self.width, self.y + self.height])
    }

    fn spots(&self) -> Vec<[f32; 2]> {
        if self.points.is_empty() {
            let (from, to) = self.frame();
            return turned(&[from, [to[0], from[1]], to, [from[0], to[1]]], self.angle);
        }
        turned(&self.points.iter().map(|point| [self.x + point[0], self.y + point[1]]).collect::<Vec<_>>(), self.angle)
    }

    fn color(&self) -> Option<String> {
        paint(&self.stroke_color)
    }

    fn wide(&self) -> f32 {
        self.stroke_width.unwrap_or(2.).clamp(0.5, 40.)
    }
}

fn paint(color: &str) -> Option<String> {
    match color.trim() {
        "transparent" => None,
        "" | "#1e1e1e" | "#000000" | "#000" | "black" => Some("auto".into()),
        color if color.starts_with('#') && color.len() == 4 => {
            Some(format!("#{}", color[1..].chars().flat_map(|digit| [digit, digit]).collect::<String>()))
        }
        color if color.starts_with('#') && color.len() >= 7 && color.is_ascii() => Some(color[..7].into()),
        _ => Some("auto".into()),
    }
}

impl Draft<'_> {
    fn line(&mut self, spots: &[[f32; 2]], color: Option<String>, width: f32, shape: Option<Shape>, pressures: &[f32]) {
        self.mark(Nib::Pen, spots, color, width, shape, pressures);
    }

    fn mark(&mut self, tool: Nib, spots: &[[f32; 2]], color: Option<String>, width: f32, shape: Option<Shape>, pressures: &[f32]) {
        let Some(color) = color.filter(|_| !spots.is_empty()) else { return };
        let round = vibenote_core::ink::round;
        let place = |(index, spot): (usize, &[f32; 2])| {
            [round(spot[0] - self.shift[0]), round(spot[1] - self.shift[1]), pressures.get(index).copied().unwrap_or(0.5)]
        };
        self.board.stroke(Stroke { tool, color, width, shape, points: spots.iter().enumerate().map(place).collect(), ..Stroke::default() });
    }

    fn element(&mut self, element: &Element) -> Result<()> {
        let (from, to) = element.frame();
        let spot = [element.x - self.shift[0], element.y - self.shift[1]];
        match element.r#type.as_str() {
            "text" => return self.board.text(&text(element), spot, (element.width * 1.12 + 16.).round()),
            "freedraw" => self.line(&element.spots(), element.color(), element.wide() * 1.8, None, &element.pressures),
            "line" | "arrow" => self.path(element),
            "rectangle" | "ellipse" | "diamond" => {
                let kind = if element.r#type == "ellipse" { Shape::Ellipse } else { Shape::Rect };
                let flat: Vec<[f32; 2]> = match element.r#type.as_str() {
                    "diamond" => {
                        let middle = [(from[0] + to[0]) / 2., (from[1] + to[1]) / 2.];
                        vec![[middle[0], from[1]], [to[0], middle[1]], [middle[0], to[1]], [from[0], middle[1]], [middle[0], from[1]]]
                    }
                    _ => shape(kind, from, to, false).iter().map(|point| [point[0], point[1]]).collect(),
                };
                let spots = turned(&flat, element.angle);
                self.fill(element, &spots);
                self.line(&spots, element.color(), element.wide(), Some(kind), &[]);
            }
            "image" => return self.image(element, spot),
            "frame" | "magicframe" => {
                let spots: Vec<[f32; 2]> = shape(Shape::Rect, from, to, false).iter().map(|point| [point[0], point[1]]).collect();
                self.line(&spots, Some("#9aa0a6".into()), 1., Some(Shape::Rect), &[]);
                return self.board.text(element.name.as_deref().unwrap_or_default(), [spot[0], spot[1] - 30.], 240.);
            }
            "embeddable" | "iframe" => return self.board.text(element.link.as_deref().unwrap_or_default(), spot, element.width),
            _ => {}
        }
        Ok(())
    }

    fn path(&mut self, element: &Element) {
        let corners = element.spots();
        let spots = if element.roundness.is_some() { bent(&corners) } else { corners };
        if spots.len() > 3 && spots.first().zip(spots.last()).is_some_and(|(a, b)| vibenote_core::ink::far(*a, *b) < 1.) {
            self.fill(element, &spots);
        }
        self.line(&spots, element.color(), element.wide(), Some(Shape::Line), &[]);
        let count = spots.len();
        let ends =
            [(element.end_arrowhead.is_some(), count.checked_sub(2), count.saturating_sub(1)), (element.start_arrowhead.is_some(), Some(1), 0)];
        for (_, before, tip) in ends.into_iter().filter(|(wanted, ..)| *wanted && count > 1) {
            let head = shape(Shape::Arrow, spots[before.unwrap_or(0)], spots[tip], false);
            let wing = |index: usize| {
                let (tip, far) = (head[1], head[index]);
                let long = (far[0] - tip[0]).hypot(far[1] - tip[1]).max(0.01);
                [tip[0] + (far[0] - tip[0]) / long * 14., tip[1] + (far[1] - tip[1]) / long * 14.]
            };
            self.line(&[wing(2), spots[tip], wing(4)], element.color(), element.wide(), Some(Shape::Line), &[]);
        }
    }

    fn fill(&mut self, element: &Element, spots: &[[f32; 2]]) {
        if element.background_color.is_empty() || element.background_color == "transparent" {
            return;
        }
        let solid = element.fill_style == "solid";
        let (gap, wide) = if solid { (5., 5.) } else { (9., 1.5) };
        for line in hatch(spots, gap, solid) {
            self.mark(Nib::Marker, &line, paint(&element.background_color), wide, Some(Shape::Line), &[]);
        }
    }

    fn image(&mut self, element: &Element, spot: [f32; 2]) -> Result<()> {
        let id = element.file_id.as_deref().unwrap_or_default();
        let size = [element.width.abs(), element.height.abs()];
        if let Some(link) = self.drawing.links.get(id) {
            let ending = link.rsplit('.').next().unwrap_or_default().to_lowercase();
            let shown = crate::canvas::PICTURES.contains(&ending.as_str());
            return match (self.find)(link).filter(|_| shown) {
                Some(file) => self.board.file(split(link).1, &std::fs::read(file)?, Kind::Image, spot, size),
                None => self.board.text(&format!("![[{link}]]"), spot, size[0]),
            };
        }
        let Some((head, data)) = self.drawing.files.get(id).and_then(|file| file.data.split_once(";base64,")) else { return Ok(()) };
        let ending = head.rsplit('/').next().unwrap_or("png").replace("jpeg", "jpg").replace("svg+xml", "svg");
        self.board.file(&format!("{}.{ending}", t("Picture")), &STANDARD.decode(data)?, Kind::Image, spot, size)
    }
}

fn text(element: &Element) -> String {
    let size = element.font_size.unwrap_or(20.);
    let front = if size >= 34. {
        "# "
    } else if size >= 27. {
        "## "
    } else {
        ""
    };
    let lines = element.text.lines().map(|line| if line.trim().is_empty() { String::new() } else { format!("{front}{line}") });
    let mut text = lines.collect::<Vec<_>>().join("\n");
    if let Some(link) = element.link.as_deref().filter(|link| !link.is_empty() && !text.contains(*link)) {
        text.push('\n');
        text.push_str(link);
    }
    text
}

#[cfg(test)]
mod tests;
