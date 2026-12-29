use crate::pictures::to_render;
use gpui::{Pixels, RenderImage, Size, px, size};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use image::RgbaImage;
use std::path::Path;
use std::sync::Arc;

pub struct Book {
    pdf: Pdf,
    pub sizes: Vec<(f32, f32)>,
}

impl Book {
    pub fn new(data: Vec<u8>) -> Option<Self> {
        let pdf = Pdf::new(data).ok()?;
        let sizes: Vec<_> = pdf.pages().iter().map(|page| page.render_dimensions()).collect();
        (!sizes.is_empty()).then_some(Self { pdf, sizes })
    }

    pub fn image(&self, page: usize, scale: f32) -> Option<RgbaImage> {
        let settings = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
        let page = self.pdf.pages().get(page)?;
        let pixmap = hayro::render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &settings);
        Some(image::load_from_memory(&pixmap.into_png().ok()?).ok()?.into_rgba8())
    }
}

pub fn pages(path: &Path) -> Vec<(f32, f32)> {
    std::fs::read(path).ok().and_then(Book::new).map(|book| book.sizes).unwrap_or_default()
}

pub fn render(path: &Path, page: u32, side: u32) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
    let book = Book::new(std::fs::read(path).ok()?)?;
    let (wide, high) = *book.sizes.get(page as usize)?;
    let scale = (side as f32 / wide.max(1.)).min(8000. / high.max(1.));
    Some((to_render(book.image(page as usize, scale)?), size(px(wide), px(high))))
}
