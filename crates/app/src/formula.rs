use crate::pictures::to_render;
use gpui::{Pixels, RenderImage, Rgba, Size, px, size};
use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_render::{RenderOptions, render_to_png};
use ratex_types::{color::Color, math_style::MathStyle};
use std::sync::Arc;

const EDGE: f32 = 1.;

pub fn render(text: &str, display: bool, letters: Pixels, color: Rgba, scale: f32) -> Option<(Arc<RenderImage>, Size<Pixels>, Pixels)> {
    if text.trim().is_empty() || text.len() > 4000 {
        return None;
    }
    let tree = ratex_parser::parse(text).ok()?;
    let style = if display { MathStyle::Display } else { MathStyle::Text };
    let options = LayoutOptions::default().with_style(style).with_color(Color { r: color.r, g: color.g, b: color.b, a: color.a });
    let boxed = layout(&tree, &options);
    validate_layout(&boxed).ok()?;
    let list = to_display_list(&boxed);
    let em = letters.as_f32() * 1.12;
    let render = RenderOptions {
        font_size: em,
        padding: EDGE,
        background_color: Color { r: 0., g: 0., b: 0., a: 0. },
        font_dir: String::new(),
        device_pixel_ratio: scale,
    };
    let png = render_to_png(&list, &render).ok()?;
    let image = image::load_from_memory(&png).ok()?.into_rgba8();
    let area = size(px(image.width() as f32 / scale), px(image.height() as f32 / scale));
    Some((to_render(image), area, px(list.depth as f32 * em + EDGE)))
}
