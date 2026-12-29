use super::{Figure, Live};
use crate::sheet::face;
use crate::theme::Colors;
use gpui::{
    App, Bounds, Corners, FontWeight, Hsla, PathBuilder, Pixels, Point, ShapedLine, SharedString, TextAlign, TextRun, Window, fill, point, px, size,
};

pub struct Brush<'a> {
    pub figure: &'a Figure,
    pub live: &'a mut Live,
    pub area: Bounds<Pixels>,
    pub mouse: Option<Point<Pixels>>,
    pub c: Colors,
    pub scale: f32,
    pub window: &'a mut Window,
    pub cx: &'a mut App,
}

#[derive(Clone, Copy)]
pub struct Ink {
    pub size: f32,
    pub weight: f32,
    pub color: Hsla,
}

impl Brush<'_> {
    pub fn px(&self, value: f32) -> Pixels {
        px(value * self.scale)
    }

    pub fn low(&self) -> Ink {
        Ink { size: 11.5, weight: 400., color: self.c.low.into() }
    }

    pub fn line(&self, text: &str, ink: Ink) -> ShapedLine {
        let mut font = face(false);
        font.weight = FontWeight(ink.weight);
        let run = TextRun { len: text.len(), font, color: ink.color, background_color: None, underline: None, strikethrough: None };
        self.window.text_system().shape_line(SharedString::from(text.to_string()), self.px(ink.size), &[run], None)
    }

    pub fn fitting(&self, text: &str, ink: Ink, room: Pixels) -> ShapedLine {
        let line = self.line(text, ink);
        if line.width() <= room {
            return line;
        }
        let end = line.closest_index_for_x((room - self.px(10.)).max(px(0.)));
        self.line(&format!("{}…", text[..end].trim_end()), ink)
    }

    pub fn write(&mut self, line: &ShapedLine, at: Point<Pixels>, anchor: f32) {
        let high = self.px(16.);
        let at = point(at.x - line.width() * anchor, at.y - high / 2.);
        let _ = line.paint(at, high, TextAlign::Left, None, self.window, self.cx);
    }

    pub fn rect(&mut self, area: Bounds<Pixels>, color: Hsla, corners: Corners<Pixels>) {
        self.window.paint_quad(fill(area, color).corner_radii(corners));
    }

    pub fn dot(&mut self, at: Point<Pixels>, radius: Pixels, color: Hsla) {
        let ring = self.px(2.);
        for (radius, color) in [(radius + ring, self.c.panel.into()), (radius, color)] {
            let area = Bounds::centered_at(at, size(radius * 2., radius * 2.));
            self.rect(area, color, Corners::all(radius));
        }
    }

    pub fn shape(&mut self, spots: &[Point<Pixels>], color: Hsla) {
        let Some((first, rest)) = spots.split_first() else { return };
        let mut builder = PathBuilder::fill();
        builder.move_to(*first);
        rest.iter().for_each(|spot| builder.line_to(*spot));
        builder.close();
        if let Ok(path) = builder.build() {
            self.window.paint_path(path, color);
        }
    }

    pub fn stroke(&mut self, spots: &[Point<Pixels>], wide: f32, color: Hsla) {
        let Some((first, rest)) = spots.split_first().filter(|(_, rest)| !rest.is_empty()) else { return };
        let mut builder = PathBuilder::stroke(self.px(wide));
        builder.move_to(*first);
        rest.iter().for_each(|spot| builder.line_to(*spot));
        if let Ok(path) = builder.build() {
            self.window.paint_path(path, color);
        }
    }

    pub fn color(&self, index: usize) -> Hsla {
        let dim = self.live.dim.get(index).copied().unwrap_or(1.);
        self.figure.color(index, self.c.dark).opacity(dim)
    }

    pub fn on(&self, color: Hsla) -> Hsla {
        if crate::tones::light(color.into()) > 0.36 { gpui::black().opacity(0.82) } else { gpui::white() }
    }
}
