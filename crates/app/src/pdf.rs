use crate::pictures::to_render;
use gpui::{Pixels, RenderImage, Size, px, size};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use std::path::Path;
use std::sync::Arc;

pub fn pages(path: &Path) -> Vec<(f32, f32)> {
    let Some(pdf) = std::fs::read(path).ok().and_then(|data| Pdf::new(data).ok()) else { return Vec::new() };
    pdf.pages().iter().map(|page| page.render_dimensions()).collect()
}

pub fn render(path: &Path, page: u32, side: u32) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
    let pdf = Pdf::new(std::fs::read(path).ok()?).ok()?;
    let page = pdf.pages().get(page as usize)?;
    let (wide, high) = page.render_dimensions();
    let scale = (side as f32 / wide.max(1.)).min(8000. / high.max(1.));
    let settings = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
    let pixmap = hayro::render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &settings);
    let png = pixmap.into_png().ok()?;
    let image = image::load_from_memory(&png).ok()?.into_rgba8();
    Some((to_render(image), size(px(wide), px(high))))
}
