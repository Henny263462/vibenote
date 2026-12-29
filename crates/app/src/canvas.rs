use crate::sheet::Shaped;
use gpui::{
    App, Bounds, BoxShadow, Corners, FontWeight, Hsla, PathBuilder, Pixels, Point, RenderImage, ShapedLine, SharedString, TextAlign, TextRun,
    TransformationMatrix, Window, fill, outline, point, px,
};
use std::ops::Deref;
use std::sync::Arc;
use vibenote_core::markdown::Align;

pub struct Words {
    pub line: ShapedLine,
    pub color: Hsla,
}

impl Deref for Words {
    type Target = ShapedLine;

    fn deref(&self) -> &ShapedLine {
        &self.line
    }
}

pub trait Canvas {
    fn window(&mut self) -> &mut Window;
    fn is_calm(&self) -> bool;
    fn again(&mut self);
    fn fill(&mut self, area: Bounds<Pixels>, color: Hsla, round: Corners<Pixels>);
    fn frame(&mut self, area: Bounds<Pixels>, color: Hsla, round: Corners<Pixels>);
    fn words(&mut self, words: &Words, at: Point<Pixels>, high: Pixels);
    fn text(&mut self, text: &Shaped, at: Point<Pixels>);
    fn image(&mut self, area: Bounds<Pixels>, image: &Arc<RenderImage>, round: Pixels);
    fn icon(&mut self, name: &str, area: Bounds<Pixels>, color: Hsla);
    fn shape(&mut self, spots: &[Point<Pixels>], color: Hsla);
    fn line(&mut self, spots: &[Point<Pixels>], wide: Pixels, color: Hsla);
    fn shadow(&mut self, area: Bounds<Pixels>, round: Corners<Pixels>, shadow: BoxShadow);
}

pub struct Screen<'a> {
    pub window: &'a mut Window,
    pub cx: &'a mut App,
}

impl Screen<'_> {
    fn path(&mut self, mut builder: PathBuilder, spots: &[Point<Pixels>], close: bool, color: Hsla) {
        let Some((first, rest)) = spots.split_first().filter(|(_, rest)| !rest.is_empty()) else { return };
        builder.move_to(*first);
        rest.iter().for_each(|spot| builder.line_to(*spot));
        if close {
            builder.close();
        }
        if let Ok(path) = builder.build() {
            self.window.paint_path(path, color);
        }
    }
}

impl Canvas for Screen<'_> {
    fn window(&mut self) -> &mut Window {
        self.window
    }

    fn is_calm(&self) -> bool {
        self.cx.reduce_motion()
    }

    fn again(&mut self) {
        self.window.request_animation_frame();
    }

    fn fill(&mut self, area: Bounds<Pixels>, color: Hsla, round: Corners<Pixels>) {
        self.window.paint_quad(fill(area, color).corner_radii(round));
    }

    fn frame(&mut self, area: Bounds<Pixels>, color: Hsla, round: Corners<Pixels>) {
        self.window.paint_quad(outline(area, color, gpui::BorderStyle::Solid).corner_radii(round));
    }

    fn words(&mut self, words: &Words, at: Point<Pixels>, high: Pixels) {
        let _ = words.line.paint(at, high, TextAlign::Left, None, self.window, self.cx);
    }

    fn text(&mut self, text: &Shaped, at: Point<Pixels>) {
        let way = match text.align {
            Align::Left => TextAlign::Left,
            Align::Center => TextAlign::Center,
            Align::Right => TextAlign::Right,
        };
        let room = (text.align != Align::Left).then(|| Bounds::new(at, text.size));
        let _ = text.line.paint(at, text.high, way, room, self.window, self.cx);
    }

    fn image(&mut self, area: Bounds<Pixels>, image: &Arc<RenderImage>, round: Pixels) {
        let _ = self.window.paint_image(area, area, Corners::all(round), image.clone(), 0, false);
    }

    fn icon(&mut self, name: &str, area: Bounds<Pixels>, color: Hsla) {
        let path = SharedString::from(format!("icons/{name}.svg"));
        let _ = self.window.paint_svg(area, path, None, TransformationMatrix::unit(), color, self.cx);
    }

    fn shape(&mut self, spots: &[Point<Pixels>], color: Hsla) {
        self.path(PathBuilder::fill(), spots, true, color);
    }

    fn line(&mut self, spots: &[Point<Pixels>], wide: Pixels, color: Hsla) {
        self.path(PathBuilder::stroke(wide), spots, false, color);
    }

    fn shadow(&mut self, area: Bounds<Pixels>, round: Corners<Pixels>, shadow: BoxShadow) {
        self.window.paint_drop_shadows(area, round, &[shadow]);
    }
}

pub fn check(area: Bounds<Pixels>, state: char, c: &crate::theme::Colors, to: &mut dyn Canvas) {
    let round = Corners::all(area.size.width * 0.28);
    if state == ' ' {
        return to.frame(area, c.track.into(), round);
    }
    let (color, name) = match state {
        'x' | 'X' => (c.main, "check"),
        '-' => (c.track, "min"),
        '!' => (c.danger, "warn"),
        _ => (c.track, "more"),
    };
    to.fill(area, color.into(), round);
    let gap = area.size.width * 0.14;
    to.icon(name, Bounds::from_corners(area.origin + point(gap, gap), area.bottom_right() - point(gap, gap)), c.on_main);
}

pub fn thin(at: Point<Pixels>, wide: Pixels) -> Bounds<Pixels> {
    Bounds::new(at, gpui::size(wide, px(1.)))
}

pub fn label(window: &Window, text: &str, letters: Pixels, weight: f32, color: Hsla) -> Words {
    let mut font = crate::sheet::face(false);
    font.weight = FontWeight(weight);
    let run = TextRun { len: text.len(), font, color, background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(SharedString::from(text.to_string()), letters, &[run], None);
    Words { line, color }
}
