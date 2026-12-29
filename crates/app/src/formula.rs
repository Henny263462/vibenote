use crate::pictures::to_render;
use gpui::{Bounds, Pixels, RenderImage, Rgba, Size, point, px, size};
use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_render::{RenderOptions, render_to_png};
use ratex_svg::{SvgColorSyntax, SvgOptions, render_to_svg_with_color_syntax};
use ratex_types::{
    color::Color,
    display_item::{DisplayItem, DisplayList},
    math_style::MathStyle,
};
use resvg::usvg::Tree;
use std::sync::Arc;

const EDGE: f32 = 1.;
const GROW: f32 = 1.12;

fn list_of(text: &str, display: bool, color: Rgba) -> Option<DisplayList> {
    if text.trim().is_empty() || text.len() > 4000 {
        return None;
    }
    let tree = ratex_parser::parse(text).ok()?;
    let style = if display { MathStyle::Display } else { MathStyle::Text };
    let options = LayoutOptions::default().with_style(style).with_color(Color { r: color.r, g: color.g, b: color.b, a: color.a });
    let boxed = layout(&tree, &options);
    validate_layout(&boxed).ok()?;
    Some(to_display_list(&boxed))
}

pub fn marks(text: &str, letters: Pixels) -> Vec<Bounds<Pixels>> {
    let em = letters.as_f32() * GROW;
    let mine = |color: &Color| [color.r, color.g, color.b].iter().zip([1., 2., 3.]).all(|(part, wanted)| (part * 255. - wanted).abs() < 0.4);
    let place =
        |x: f64, y: f64, high: f64| Bounds::new(point(px(x as f32 * em + EDGE), px(y as f32 * em + EDGE)), size(px(1.), px(high as f32 * em)));
    let list = list_of(text, true, Rgba::default());
    let items = list.iter().flat_map(|list| &list.items);
    items
        .filter_map(|item| match item {
            DisplayItem::Rect { x, y, height, color, .. } if mine(color) => Some(place(*x, *y, *height)),
            DisplayItem::Line { x, y, thickness, color, .. } if mine(color) => Some(place(*x, *y - *thickness / 2., *thickness)),
            _ => None,
        })
        .collect()
}

pub fn render(text: &str, display: bool, letters: Pixels, color: Rgba, scale: f32) -> Option<(Arc<RenderImage>, Size<Pixels>, Pixels)> {
    let list = list_of(text, display, color)?;
    let em = letters.as_f32() * GROW;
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

pub fn tree(text: &str, display: bool, letters: Pixels, color: Rgba) -> Option<Tree> {
    let list = list_of(text, display, color)?;
    let options = SvgOptions { font_size: (letters.as_f32() * GROW) as f64, padding: EDGE as f64, embed_glyphs: true, ..SvgOptions::default() };
    crate::vector::parse(&render_to_svg_with_color_syntax(&list, &options, SvgColorSyntax::Rgb))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibenote_core::math::{CARET, Editor};

    #[test]
    fn finds_every_place_in_a_formula() {
        let editor = Editor::new("\\frac{a}{b}+\\sqrt{x^2}");
        let places = editor.places();
        for place in &places {
            let text = editor.shown(&[place], &|_| "\\square".into());
            assert!(text.contains(CARET));
            assert_eq!(marks(&text, px(20.)).len(), 1, "{text}");
        }
        assert_eq!(marks(&editor.latex(), px(20.)).len(), 0);
    }
}
