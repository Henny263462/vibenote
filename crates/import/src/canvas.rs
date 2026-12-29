use anyhow::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use vibenote_core::ink::{Frame, shape};
use vibenote_core::model::{ASSETS, INK, Ink, Item, Kind, LAYOUT, Layout, Nib, Shape, Stroke};
use vibenote_core::names::{free, slug};
use vibenote_core::vault::split;
use vibenote_core::{files, ids};

const PICTURES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];
const COLORS: [&str; 6] = ["#e5484d", "#f0883e", "#e0b000", "#30a46c", "#12a5b8", "#8e5bd6"];
const LABEL: f32 = 180.;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Canvas {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Node {
    id: String,
    r#type: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    text: String,
    file: String,
    subpath: String,
    url: String,
    label: String,
    color: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Edge {
    from_node: String,
    from_side: String,
    from_end: String,
    to_node: String,
    to_side: String,
    to_end: String,
    label: String,
    color: String,
}

struct Board<'a> {
    root: &'a Path,
    place: std::path::PathBuf,
    names: &'a HashMap<String, String>,
    items: Vec<Item>,
    strokes: Vec<Stroke>,
}

pub fn write(canvas: &Canvas, root: &Path, path: &str, names: &HashMap<String, String>) -> Result<()> {
    let least = |side: fn(&Node) -> f32| canvas.nodes.iter().map(side).reduce(f32::min).unwrap_or(0.);
    let (left, top) = (least(|node| node.x), least(|node| node.y));
    let frame = |node: &Node| Frame::new(node.x - left, node.y - top, node.width, node.height);
    let mut board = Board { root, place: root.join(path), names, items: Vec::new(), strokes: Vec::new() };
    std::fs::create_dir_all(&board.place)?;
    let (groups, others): (Vec<&Node>, Vec<&Node>) = canvas.nodes.iter().partition(|node| node.r#type == "group");
    for node in groups.into_iter().chain(others) {
        board.node(node, frame(node))?;
    }
    for edge in &canvas.edges {
        let find = |id: &str| canvas.nodes.iter().find(|node| node.id == id).map(frame);
        if let (Some(from), Some(to)) = (find(&edge.from_node), find(&edge.to_node)) {
            board.edge(edge, from, to)?;
        }
    }
    board.finish(split(path).1)
}

impl Board<'_> {
    fn node(&mut self, node: &Node, frame: Frame) -> Result<()> {
        let spot = [frame.left, frame.top];
        match node.r#type.as_str() {
            "group" => {
                self.stroke(Shape::Rect, spot, [frame.right, frame.bottom], &node.color);
                self.text(&node.label, [spot[0] + 12., spot[1] + 8.], (node.width - 24.).max(LABEL))
            }
            "file" => self.file(node, spot),
            "link" => self.text(&node.url, spot, node.width),
            _ => self.text(&node.text, spot, node.width),
        }
    }

    fn file(&mut self, node: &Node, spot: [f32; 2]) -> Result<()> {
        let from = self.root.join(&node.file);
        let name = split(&node.file).1;
        let ending = name.rsplit_once('.').map(|(_, ending)| ending.to_lowercase()).unwrap_or_default();
        let kind = match ending.as_str() {
            "pdf" => Kind::Pdf,
            ending if PICTURES.contains(&ending) => Kind::Image,
            _ => {
                let target = self.names.get(&node.file.to_lowercase()).map_or(node.file.as_str(), String::as_str);
                let target = target.strip_suffix(".md").unwrap_or(target);
                return self.text(&format!("![[{target}{}]]", node.subpath), spot, node.width);
            }
        };
        if !from.is_file() {
            return self.text(&format!("![[{}]]", node.file), spot, node.width);
        }
        let folder = self.place.join(ASSETS);
        std::fs::create_dir_all(&folder)?;
        let name = free(&folder, name.rsplit_once('.').map_or(name, |(stem, _)| stem), &format!(".{ending}"));
        std::fs::copy(&from, folder.join(&name))?;
        let mut item = Item::new(kind, format!("{ASSETS}/{name}"), spot[0], spot[1]);
        (item.w, item.h) = (Some(node.width), Some(node.height));
        item.page = (kind == Kind::Pdf).then_some(1);
        self.put(item);
        Ok(())
    }

    fn text(&mut self, text: &str, spot: [f32; 2], wide: f32) -> Result<()> {
        if text.trim().is_empty() {
            return Ok(());
        }
        let name = free(&self.place, &slug(text.lines().next().unwrap_or_default()), ".md");
        files::write(&self.place.join(&name), text.as_bytes())?;
        self.put(Item { w: Some(wide.max(60.)), ..Item::new(Kind::Text, name, spot[0], spot[1]) });
        Ok(())
    }

    fn put(&mut self, item: Item) {
        self.items.push(Item { z: self.items.len() as i64 + 1, ..item });
    }

    fn stroke(&mut self, kind: Shape, from: [f32; 2], to: [f32; 2], tint: &str) {
        let points = shape(kind, from, to, false);
        self.strokes.push(Stroke { id: ids::fresh(), tool: Nib::Pen, color: color(tint), width: 2., shape: Some(kind), points, ..Stroke::default() });
    }

    fn edge(&mut self, edge: &Edge, from: Frame, to: Frame) -> Result<()> {
        let start = side(&from, &edge.from_side, &to);
        let end = side(&to, &edge.to_side, &from);
        let (ahead, behind) = (edge.to_end != "none", edge.from_end == "arrow");
        match (ahead, behind) {
            (true, _) => self.stroke(Shape::Arrow, start, end, &edge.color),
            (false, true) => self.stroke(Shape::Arrow, end, start, &edge.color),
            (false, false) => self.stroke(Shape::Line, start, end, &edge.color),
        }
        let middle = [(start[0] + end[0]) / 2. + 8., (start[1] + end[1]) / 2. + 4.];
        self.text(&edge.label, middle, LABEL)
    }

    fn finish(self, title: &str) -> Result<()> {
        let Self { place, mut items, strokes, .. } = self;
        if !strokes.is_empty() {
            let name = format!("zeichnung{INK}");
            files::write_json(&place.join(&name), &Ink { format: "vibenote/ink@1".into(), strokes, ..Ink::default() })?;
            items.push(Item { z: items.len() as i64 + 1, ..Item::new(Kind::Ink, name, 0., 0.) });
        }
        files::write_json(&place.join(LAYOUT), &Layout { title: title.into(), items, ..Layout::default() })
    }
}

fn side(frame: &Frame, side: &str, other: &Frame) -> [f32; 2] {
    let middle = |frame: &Frame| [(frame.left + frame.right) / 2., (frame.top + frame.bottom) / 2.];
    let ([x, y], [far_x, far_y]) = (middle(frame), middle(other));
    let nearest = match ((far_x - x).abs() >= (far_y - y).abs(), far_x > x, far_y > y) {
        (true, true, _) => "right",
        (true, false, _) => "left",
        (false, _, true) => "bottom",
        (false, _, false) => "top",
    };
    match if side.is_empty() { nearest } else { side } {
        "left" => [frame.left, y],
        "right" => [frame.right, y],
        "top" => [x, frame.top],
        _ => [x, frame.bottom],
    }
}

fn color(name: &str) -> String {
    let preset = name.parse::<usize>().ok().and_then(|number| COLORS.get(number.wrapping_sub(1)));
    match preset {
        Some(color) => (*color).into(),
        None if name.len() == 7 && name.starts_with('#') => name.into(),
        None => "auto".into(),
    }
}
