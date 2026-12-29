use super::{Frame, Spot, change, frame};
use crate::ids::fresh;
use crate::model::{Nib, Shape, Stroke};
use roxmltree::{Document, Node};
use std::sync::Arc;

const FORMAT: &str = "vibenote/ink@1";
const DARK: &str = "<style>@media (prefers-color-scheme: dark) { svg { color: #e8e8e8 } }</style>";

pub struct Sketch {
    pub strokes: Vec<Stroke>,
    pub spot: Spot,
    pub others: Vec<String>,
}

pub fn area(strokes: &[Arc<Stroke>]) -> Frame {
    let all = strokes.iter().filter(|stroke| !stroke.points.is_empty()).map(|stroke| frame(stroke));
    let all = all.reduce(Frame::join).unwrap_or_else(|| Frame::new(0., 0., 1., 1.));
    Frame::between([all.left.floor(), all.top.floor()], [all.right.ceil(), all.bottom.ceil()])
}

pub fn write(strokes: &[Arc<Stroke>], others: &[String]) -> String {
    let area = area(strokes);
    let (wide, high) = (area.wide(), area.high());
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" data-format=\"{FORMAT}\" viewBox=\"{} {} {wide} {high}\" width=\"{wide}\" height=\"{high}\" fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n{DARK}\n",
        area.left, area.top
    );
    for stroke in strokes {
        out.push_str(&line(stroke));
    }
    for other in others {
        out.push_str(other);
        out.push('\n');
    }
    out.push_str("</svg>\n");
    out
}

fn line(stroke: &Stroke) -> String {
    let (class, clear) = if stroke.tool == Nib::Marker { ("marker", " stroke-opacity=\"0.4\"") } else { ("pen", "") };
    let color = if stroke.color == "auto" { "currentColor".into() } else { crate::export::escape(&stroke.color) };
    let points: Vec<String> = stroke.points.iter().map(|[x, y, _]| format!("{x},{y}")).collect();
    let mut more = String::new();
    if let Some(shape) = stroke.shape.and_then(|shape| serde_json::to_value(shape).ok()) {
        more.push_str(&format!(" data-shape=\"{}\"", shape.as_str().unwrap_or_default()));
    }
    if stroke.points.iter().any(|point| point[2] != 0.5) {
        let pressure: Vec<String> = stroke.points.iter().map(|point| point[2].to_string()).collect();
        more.push_str(&format!(" data-pressure=\"{}\"", pressure.join(" ")));
    }
    if !stroke.rest.is_empty() {
        let rest = serde_json::to_string(&stroke.rest).unwrap_or_default();
        more.push_str(&format!(" data-more=\"{}\"", crate::export::escape(&rest)));
    }
    let id = crate::export::escape(&stroke.id);
    let (wide, points) = (stroke.width, points.join(" "));
    format!("<polyline id=\"{id}\" class=\"{class}\" stroke=\"{color}\" stroke-width=\"{wide}\"{clear} points=\"{points}\"{more}/>\n")
}

pub fn read(text: &str) -> Option<Sketch> {
    let file = Document::parse(text).ok()?;
    let root = file.root_element();
    if root.attribute("data-format") != Some(FORMAT) {
        return None;
    }
    let spot = numbers(root.attribute("viewBox").unwrap_or_default());
    let mut sketch = Sketch { strokes: Vec::new(), spot: [*spot.first().unwrap_or(&0.), *spot.get(1).unwrap_or(&0.)], others: Vec::new() };
    for node in root.children().filter(Node::is_element).filter(|node| node.tag_name().name() != "style") {
        match stroke(&node) {
            Some(stroke) => sketch.strokes.push(stroke),
            None => sketch.others.push(text[node.range()].into()),
        }
    }
    Some(sketch)
}

fn stroke(node: &Node) -> Option<Stroke> {
    if !matches!(node.tag_name().name(), "polyline" | "polygon" | "line") {
        return None;
    }
    let mut flat = numbers(node.attribute("points").unwrap_or_default());
    if node.tag_name().name() == "line" {
        flat = ["x1", "y1", "x2", "y2"].iter().map(|name| node.attribute(*name).and_then(|value| value.parse().ok()).unwrap_or(0.)).collect();
    } else if node.tag_name().name() == "polygon" && flat.len() >= 2 {
        flat.extend([flat[0], flat[1]]);
    }
    let pressure = numbers(node.attribute("data-pressure").unwrap_or_default());
    let points: Vec<[f32; 3]> =
        flat.as_chunks::<2>().0.iter().enumerate().map(|(index, spot)| [spot[0], spot[1], pressure.get(index).copied().unwrap_or(0.5)]).collect();
    let shape = node.attribute("data-shape").and_then(|name| serde_json::from_value::<Shape>(name.into()).ok());
    let shape = shape.or_else(|| (node.tag_name().name() != "polyline").then_some(Shape::Line));
    let color = node.attribute("stroke").filter(|color| *color != "currentColor").unwrap_or("auto");
    (!points.is_empty()).then(|| Stroke {
        id: node.attribute("id").map_or_else(fresh, String::from),
        tool: if node.attribute("class") == Some("marker") { Nib::Marker } else { Nib::Pen },
        color: color.into(),
        width: node.attribute("stroke-width").and_then(|wide| wide.parse().ok()).unwrap_or(2.),
        shape,
        points,
        rest: node.attribute("data-more").and_then(|rest| serde_json::from_str(rest).ok()).unwrap_or_default(),
    })
}

fn numbers(text: &str) -> Vec<f32> {
    text.split([' ', ',', '\n', '\t']).filter_map(|part| part.parse().ok()).collect()
}

impl Sketch {
    pub fn moved(mut self, to: Spot) -> Self {
        let by = [to[0] - self.spot[0], to[1] - self.spot[1]];
        if by[0].abs() > 0.01 || by[1].abs() > 0.01 {
            self.strokes = self.strokes.iter().map(|stroke| change(stroke, |spot| [spot[0] + by[0], spot[1] + by[1]], 1.)).collect();
        }
        self
    }
}
