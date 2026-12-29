use hayro_cmap::BfString;
use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, interpret_page,
};
use hayro_syntax::Pdf;
use kurbo::{Affine, BezPath, Point, Rect};
use std::path::Path;

const PAGES: usize = 1500;

#[derive(Default)]
struct Reader {
    text: String,
    end: Point,
}

pub fn text(path: &Path) -> Option<String> {
    let pdf = Pdf::new(std::fs::read(path).ok()?).ok()?;
    let cache = InterpreterCache::new();
    let mut reader = Reader::default();
    for page in pdf.pages().iter().take(PAGES) {
        let mut context = Context::new(Affine::IDENTITY, Rect::new(0., 0., 1., 1.), &cache, pdf.xref(), InterpreterSettings::default());
        interpret_page(page, &mut context, &mut reader);
        reader.text.push('\n');
        if reader.text.len() > super::MOST {
            break;
        }
    }
    Some(reader.text)
}

impl Device<'_> for Reader {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}

    fn push_clip_path(&mut self, _: &ClipPath) {}

    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'_>>, _: BlendMode, _: bool, _: bool) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let place = props.transform * glyph.transform();
            let (start, up) = (place * Point::ZERO, place * Point::new(0., 1000.));
            let size = start.distance(up).max(0.1);
            let wide = match &**glyph {
                Glyph::Outline(outline) => outline.advance_width(),
                Glyph::Type3(drawn) => drawn.advance_width(),
            };
            if (start.y - self.end.y).abs() > size * 0.6 {
                self.part('\n');
            } else if start.x - self.end.x > size * 0.18 || start.x < self.end.x - size {
                self.part(' ');
            }
            self.end = place * Point::new(wide.unwrap_or(500.) as f64, 0.);
            match glyph.as_unicode() {
                Some(BfString::Char(letter)) if letter.is_control() => self.part(' '),
                Some(BfString::Char(letter)) => self.text.push(letter),
                Some(BfString::String(letters)) => self.text.push_str(&letters),
                None => {}
            }
        }
    }

    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {}

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

impl Reader {
    fn part(&mut self, mark: char) {
        if mark == '\n' && self.text.ends_with(' ') {
            self.text.pop();
        }
        if !self.text.is_empty() && !self.text.ends_with([' ', '\n']) {
            self.text.push(mark);
        }
    }
}
