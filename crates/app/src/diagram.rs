use crate::theme::Colors;
use gpui::{Pixels, RenderImage, Rgba, Size, rgb, size};
use resvg::usvg::Tree;
use std::sync::Arc;
use vibenote_core::diagram::{Look, draw};
use vibenote_lang::t;

pub type Drawing = Result<(Arc<RenderImage>, Size<Pixels>), String>;

fn mix(from: Rgba, to: Rgba, share: f32) -> Rgba {
    let part = |from: f32, to: f32| from + (to - from) * share;
    Rgba { r: part(from.r, to.r), g: part(from.g, to.g), b: part(from.b, to.b), a: 1. }
}

fn bytes(color: Rgba) -> [u8; 3] {
    [color.r, color.g, color.b].map(|part| (part * 255.).round() as u8)
}

fn code(color: Rgba) -> String {
    let [r, g, b] = bytes(color);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn look(c: &Colors) -> Look {
    let share = if c.dark { 0.62 } else { 0.78 };
    let list: Vec<Rgba> = (0..6).map(|index| crate::chart::PALETTES[0].color(index, c.dark).into()).collect();
    Look {
        text: code(c.text),
        quiet: code(c.mid),
        back: code(c.panel),
        fill: code(mix(c.accent, c.panel, if c.dark { 0.78 } else { 0.9 })),
        edge: code(mix(c.accent, c.panel, 0.15)),
        group: code(c.code),
        line: code(c.track),
        note: code(mix(rgb(0xf2b01e), c.panel, if c.dark { 0.75 } else { 0.8 })),
        soft: list.iter().map(|color| code(mix(*color, c.panel, share))).collect(),
        strong: list.iter().map(|color| code(*color)).collect(),
    }
}

pub fn tree(text: &str, c: &Colors) -> Result<Tree, String> {
    crate::vector::parse(&draw(text, &look(c))?).ok_or_else(|| t("The diagram cannot be drawn").to_string())
}

pub fn render(text: &str, c: &Colors, unit: f32, room: Pixels, scale: f32) -> Drawing {
    let tree = tree(text, c)?;
    let shrink = unit.min(room.as_f32() / tree.size().width());
    let area = size(gpui::px(tree.size().width() * shrink), gpui::px(tree.size().height() * shrink));
    crate::vector::draw(&tree, shrink * scale, bytes(c.panel)).map(|image| (image, area)).ok_or_else(|| t("The diagram cannot be drawn").to_string())
}
