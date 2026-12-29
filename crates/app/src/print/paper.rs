use super::fonts::Fonts;
use crate::canvas::{Canvas, Words};
use crate::pictures::{Art, Pictures};
use crate::sheet::Shaped;
use gpui::{Bounds, BoxShadow, Corners, Hsla, Pixels, Point, RenderImage, Rgba, Window, point, px};
use krilla::color::rgb::Color;
use krilla::geom::{PathBuilder, Size, Transform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke};
use krilla::surface::Surface;
use krilla_svg::{SurfaceExt, SvgSettings};
use std::collections::HashMap;
use std::sync::Arc;

const BEND: f32 = 0.5523;

#[derive(Default)]
pub struct Store {
    pub fonts: Fonts,
    pub images: HashMap<gpui::ImageId, Option<Image>>,
    pub leaves: bool,
}

pub struct Paper<'a, 's> {
    pub surface: &'a mut Surface<'s>,
    pub window: &'a mut Window,
    pub pictures: &'a Pictures,
    pub store: &'a mut Store,
}

pub fn spot(at: Point<Pixels>) -> krilla::geom::Point {
    krilla::geom::Point::from_xy(at.x.as_f32(), at.y.as_f32())
}

pub fn color(color: Hsla) -> (Color, NormalizedF32) {
    let color = Rgba::from(color);
    let [r, g, b] = [color.r, color.g, color.b].map(|part| (part.clamp(0., 1.) * 255.).round() as u8);
    (Color::new(r, g, b), NormalizedF32::new(color.a.clamp(0., 1.)).unwrap_or(NormalizedF32::ONE))
}

fn boxed(area: Bounds<Pixels>, round: Corners<Pixels>) -> PathBuilder {
    let (l, t, r, b) = (area.left().as_f32(), area.top().as_f32(), area.right().as_f32(), area.bottom().as_f32());
    let most = ((r - l).min(b - t) / 2.).max(0.);
    let [tl, tr, br, bl] = [round.top_left, round.top_right, round.bottom_right, round.bottom_left].map(|side| side.as_f32().clamp(0., most));
    let mut path = PathBuilder::new();
    let keep = 1. - BEND;
    path.move_to(l + tl, t);
    path.line_to(r - tr, t);
    path.cubic_to(r - tr * keep, t, r, t + tr * keep, r, t + tr);
    path.line_to(r, b - br);
    path.cubic_to(r, b - br * keep, r - br * keep, b, r - br, b);
    path.line_to(l + bl, b);
    path.cubic_to(l + bl * keep, b, l, b - bl * keep, l, b - bl);
    path.line_to(l, t + tl);
    path.cubic_to(l, t + tl * keep, l + tl * keep, t, l + tl, t);
    path.close();
    path
}

impl Paper<'_, '_> {
    pub fn fill_path(&mut self, path: PathBuilder, ink: Hsla) {
        let (paint, opacity) = color(ink);
        self.surface.set_stroke(None);
        self.surface.set_fill(Some(Fill { paint: paint.into(), opacity, rule: FillRule::NonZero }));
        if let Some(path) = path.finish() {
            self.surface.draw_path(&path);
        }
    }

    fn stroke_path(&mut self, path: PathBuilder, wide: f32, ink: Hsla) {
        let (paint, opacity) = color(ink);
        self.surface.set_fill(None);
        let (line_cap, line_join) = (LineCap::Round, LineJoin::Round);
        self.surface.set_stroke(Some(Stroke { paint: paint.into(), width: wide, opacity, line_cap, line_join, ..Stroke::default() }));
        if let Some(path) = path.finish() {
            self.surface.draw_path(&path);
        }
    }

    pub fn clip(&mut self, area: Bounds<Pixels>) {
        let path = boxed(area, Corners::default()).finish();
        path.iter().for_each(|path| self.surface.push_clip_path(path, &FillRule::NonZero));
    }

    fn picture(&mut self, image: &Arc<RenderImage>) -> Option<Image> {
        let made = || super::photo::make(image);
        self.store.images.entry(image.id).or_insert_with(made).clone()
    }
}

impl Canvas for Paper<'_, '_> {
    fn window(&mut self) -> &mut Window {
        self.window
    }

    fn is_calm(&self) -> bool {
        true
    }

    fn again(&mut self) {}

    fn fill(&mut self, area: Bounds<Pixels>, color: Hsla, round: Corners<Pixels>) {
        self.fill_path(boxed(area, round), color);
    }

    fn frame(&mut self, area: Bounds<Pixels>, color: Hsla, round: Corners<Pixels>) {
        let half = px(0.5);
        self.stroke_path(boxed(area.inset(half), round.map(|side| (*side - half).max(px(0.)))), 1., color);
    }

    fn words(&mut self, words: &Words, at: Point<Pixels>, high: Pixels) {
        let base = (high - words.line.ascent - words.line.descent) / 2. + words.line.ascent;
        let text = words.line.text.clone();
        self.write(&text, &words.line, &[], &[(text.len(), words.color)], |_| at + point(px(0.), base));
    }

    fn text(&mut self, text: &Shaped, at: Point<Pixels>) {
        let shift = |row: usize| text.rows.get(row).map_or(px(0.), |row| row.0);
        let place = |row: usize| at + point(shift(row), text.base() + text.high * row as f32);
        let words = text.line.text.clone();
        self.write(&words, &text.line.unwrapped_layout, text.line.wrap_boundaries(), &text.inks, place);
    }

    fn image(&mut self, area: Bounds<Pixels>, image: &Arc<RenderImage>, round: Pixels) {
        let Some(size) = Size::from_wh(area.size.width.as_f32(), area.size.height.as_f32()) else { return };
        let at = Transform::from_translate(area.left().as_f32(), area.top().as_f32());
        match self.pictures.art(image) {
            Some(Art::Drawing(tree)) => {
                self.surface.push_transform(&at);
                self.surface.draw_svg(tree, size, SvgSettings::default());
                self.surface.pop();
            }
            Some(Art::Leaf(pdf, page)) if self.store.leaves => {
                self.fill(area, gpui::white(), Corners::default());
                self.surface.push_transform(&at);
                self.surface.draw_pdf_page(pdf, size, *page);
                self.surface.pop();
            }
            _ => {
                let Some(picture) = self.picture(image) else { return };
                self.surface.set_fill(None);
                self.surface.set_stroke(None);
                let Some(edge) = boxed(area, Corners::all(round)).finish() else { return };
                self.surface.push_clip_path(&edge, &FillRule::NonZero);
                self.surface.push_transform(&at);
                self.surface.draw_image(picture, size);
                self.surface.pop();
                self.surface.pop();
            }
        }
    }

    fn icon(&mut self, name: &str, area: Bounds<Pixels>, color: Hsla) {
        let Some(size) = Size::from_wh(area.size.width.as_f32(), area.size.height.as_f32()) else { return };
        if let Some(tree) = crate::vector::icon(name, color) {
            self.surface.push_transform(&Transform::from_translate(area.left().as_f32(), area.top().as_f32()));
            self.surface.draw_svg(&tree, size, SvgSettings::default());
            self.surface.pop();
        }
    }

    fn shape(&mut self, spots: &[Point<Pixels>], color: Hsla) {
        if let Some(mut path) = trail(spots) {
            path.close();
            self.fill_path(path, color);
        }
    }

    fn line(&mut self, spots: &[Point<Pixels>], wide: Pixels, color: Hsla) {
        if let Some(path) = trail(spots) {
            self.stroke_path(path, wide.as_f32(), color);
        }
    }

    fn shadow(&mut self, _: Bounds<Pixels>, _: Corners<Pixels>, _: BoxShadow) {}
}

fn trail(spots: &[Point<Pixels>]) -> Option<PathBuilder> {
    let (first, rest) = spots.split_first().filter(|(_, rest)| !rest.is_empty())?;
    let mut path = PathBuilder::new();
    path.move_to(first.x.as_f32(), first.y.as_f32());
    rest.iter().for_each(|spot| path.line_to(spot.x.as_f32(), spot.y.as_f32()));
    Some(path)
}
