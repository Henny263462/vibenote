use super::Board;
use crate::theme::Colors;
use gpui::{FillOptions, FillRule, Hsla, Path, PathBuilder, PathStyle, Rgba, Window, point, px};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use vibenote_core::ink::{Frame, Spot, far, frame, outlines};
use vibenote_core::model::{Nib, Stroke};

struct Made {
    stroke: Arc<Stroke>,
    frame: Frame,
    spots: Rc<Vec<Vec<Spot>>>,
    path: Option<([u32; 5], Path)>,
}

#[derive(Default)]
pub struct Inks {
    made: HashMap<String, Made>,
}

impl Inks {
    fn made(&mut self, stroke: &Arc<Stroke>) -> &mut Made {
        let fresh = |stroke: &Arc<Stroke>| Made { stroke: stroke.clone(), frame: frame(stroke), spots: Rc::new(outlines(stroke)), path: None };
        let made = self.made.entry(stroke.id.clone()).or_insert_with(|| fresh(stroke));
        if !Arc::ptr_eq(&made.stroke, stroke) {
            *made = fresh(stroke);
        }
        made
    }

    pub fn frame(&mut self, stroke: &Arc<Stroke>) -> Frame {
        self.made(stroke).frame
    }

    fn tidy(&mut self, count: usize) {
        if self.made.len() > count * 2 + 500 {
            self.made.clear();
        }
    }
}

pub fn color_of(text: &str, c: &Colors) -> Hsla {
    let parsed = if text == "auto" { None } else { Rgba::try_from(text).ok() };
    let Some(color) = parsed.map(Hsla::from) else { return c.text.into() };
    let lost = if c.dark { color.l < 0.2 } else { color.l > 0.92 };
    if lost { c.text.into() } else { color }
}

impl Board {
    fn path(&self, parts: &[Vec<Spot>]) -> Option<Path> {
        let z = self.view.zoom;
        let least = 0.9 / z;
        let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions { fill_rule: FillRule::NonZero }));
        for spots in parts {
            let mut last = *spots.first()?;
            builder.move_to(self.dot(last));
            for spot in &spots[1..] {
                if far(*spot, last) < least {
                    continue;
                }
                let middle = [(last[0] + spot[0]) / 2., (last[1] + spot[1]) / 2.];
                builder.curve_to(self.dot(middle), self.dot(last));
                last = *spot;
            }
            builder.line_to(self.dot(last));
            builder.close();
        }
        builder.build().ok()
    }

    pub(super) fn paint_strokes(&mut self, nib: Nib, c: &Colors, window: &mut Window) {
        let mut inks = std::mem::take(&mut self.inks);
        let seen = self.seen();
        let at = self.area.origin;
        let place = [self.view.zoom, self.view.at[0], self.view.at[1], at.x.as_f32(), at.y.as_f32()].map(f32::to_bits);
        let hidden = self.moving_strokes();
        window.paint_layer(|window| {
            for stroke in self.page.strokes.iter().filter(|stroke| stroke.tool == nib) {
                let made = inks.made(stroke);
                if !made.frame.meets(&seen) || hidden.is_some_and(|hidden| hidden.contains(&stroke.id)) {
                    continue;
                }
                let spots = made.spots.clone();
                if made.path.as_ref().is_none_or(|(old, _)| *old != place) {
                    made.path = self.path(&spots).map(|path| (place, path));
                }
                if let Some((_, path)) = &made.path {
                    window.paint_path(path.clone(), shade(stroke, c));
                }
            }
        });
        inks.tidy(self.page.strokes.len());
        self.inks = inks;
    }

    pub(super) fn paint_stroke(&self, stroke: &Stroke, c: &Colors, window: &mut Window) {
        if let Some(path) = self.path(&outlines(stroke)) {
            window.paint_path(path, shade(stroke, c));
        }
    }

    pub(super) fn paint_line(&self, spots: &[Spot], color: Hsla, window: &mut Window) {
        let Some(first) = spots.first() else { return };
        let mut builder = PathBuilder::stroke(px(1.5)).dash_array(&[px(6.), px(4.)]);
        builder.move_to(self.dot(*first));
        spots[1..].iter().for_each(|spot| builder.line_to(self.dot(*spot)));
        if spots.len() < 2 {
            builder.line_to(self.dot(*first) + point(px(0.5), px(0.)));
        }
        if let Ok(path) = builder.build() {
            window.paint_path(path, color);
        }
    }
}

pub fn shade(stroke: &Stroke, c: &Colors) -> Hsla {
    let color = color_of(&stroke.color, c);
    if stroke.tool == Nib::Marker { color.opacity(if c.dark { 0.38 } else { 0.45 }) } else { color }
}
