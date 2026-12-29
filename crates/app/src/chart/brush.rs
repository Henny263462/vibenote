use super::{Figure, Live};
use crate::canvas::{Canvas, Words, label};
use crate::theme::Colors;
use gpui::{Bounds, Corners, Hsla, Pixels, Point, point, px, size};

pub struct Brush<'a> {
    pub figure: &'a Figure,
    pub live: &'a mut Live,
    pub area: Bounds<Pixels>,
    pub mouse: Option<Point<Pixels>>,
    pub c: Colors,
    pub scale: f32,
    pub to: &'a mut dyn Canvas,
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

    pub fn line(&mut self, text: &str, ink: Ink) -> Words {
        let letters = self.px(ink.size);
        label(self.to.window(), text, letters, ink.weight, ink.color)
    }

    pub fn fitting(&mut self, text: &str, ink: Ink, room: Pixels) -> Words {
        let line = self.line(text, ink);
        if line.width() <= room {
            return line;
        }
        let end = line.closest_index_for_x((room - self.px(10.)).max(px(0.)));
        self.line(&format!("{}…", text[..end].trim_end()), ink)
    }

    pub fn write(&mut self, line: &Words, at: Point<Pixels>, anchor: f32) {
        let high = self.px(16.);
        let at = point(at.x - line.width() * anchor, at.y - high / 2.);
        self.to.words(line, at, high);
    }

    pub fn rect(&mut self, area: Bounds<Pixels>, color: Hsla, corners: Corners<Pixels>) {
        self.to.fill(area, color, corners);
    }

    pub fn dot(&mut self, at: Point<Pixels>, radius: Pixels, color: Hsla) {
        let ring = self.px(2.);
        for (radius, color) in [(radius + ring, self.c.panel.into()), (radius, color)] {
            let area = Bounds::centered_at(at, size(radius * 2., radius * 2.));
            self.rect(area, color, Corners::all(radius));
        }
    }

    pub fn shape(&mut self, spots: &[Point<Pixels>], color: Hsla) {
        self.to.shape(spots, color);
    }

    pub fn stroke(&mut self, spots: &[Point<Pixels>], wide: f32, color: Hsla) {
        self.to.line(spots, self.px(wide), color);
    }

    pub fn color(&self, index: usize) -> Hsla {
        let dim = self.live.dim.get(index).copied().unwrap_or(1.);
        self.figure.color(index, self.c.dark).opacity(dim)
    }

    pub fn on(&self, color: Hsla) -> Hsla {
        if crate::tones::light(color.into()) > 0.36 { gpui::black().opacity(0.82) } else { gpui::white() }
    }
}
