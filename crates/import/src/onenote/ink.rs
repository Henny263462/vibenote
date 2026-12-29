use super::{HALF, INK};
use onenote_parser::contents::{EmbeddedObject, Ink, InkStroke, RichText};
use vibenote_core::ids::fresh;
use vibenote_core::ink::round;
use vibenote_core::model::{Nib, Stroke};

const PRESSURE: f32 = 0.5;

pub fn strokes(ink: &Ink, at: [f32; 2], out: &mut Vec<Stroke>) {
    let at = [at[0] + ink.offset_horizontal().unwrap_or(0.) * HALF, at[1] + ink.offset_vertical().unwrap_or(0.) * HALF];
    out.extend(ink.ink_strokes().iter().filter_map(|stroke| one(stroke, at)));
    ink.child_groups().iter().for_each(|child| strokes(child, at, out));
}

pub fn flow(text: &RichText, at: [f32; 2], out: &mut Vec<Stroke>) -> f32 {
    let (mut x, mut y, mut high) = (0., 0., 0f32);
    for object in text.embedded_objects() {
        match object {
            EmbeddedObject::Ink(container) => {
                let ink = container.ink();
                let edge = ink.bounding_box().map_or([0., 0.], |area| [area.x() * INK, area.y() * INK]);
                strokes(ink, [at[0] + x - edge[0], at[1] + y - edge[1]], out);
                let area = container.bounding_box().map(|area| (area.width() * HALF, area.height() * HALF));
                let own = ink.bounding_box().map(|area| (area.width() * INK, area.height() * INK));
                let (wide, tall) = area.or(own).unwrap_or_default();
                x += wide;
                high = high.max(tall);
            }
            EmbeddedObject::InkSpace(space) => x += space.width() * HALF,
            EmbeddedObject::InkLineBreak => {
                y += high;
                (x, high) = (0., 0.);
            }
        }
    }
    y + high
}

fn one(stroke: &InkStroke, at: [f32; 2]) -> Option<Stroke> {
    let points: Vec<[f32; 3]> = stroke
        .absolute_path()
        .iter()
        .map(|point| [round(at[0] + point.x() * INK), round(at[1] + point.y() * INK), PRESSURE])
        .filter(|point| point[0].is_finite() && point[1].is_finite())
        .collect();
    let clear = stroke.transparency().is_some_and(|clear| clear > 0);
    let tool = if clear { Nib::Marker } else { Nib::Pen };
    let width = round((stroke.width().max(stroke.height()) * INK).clamp(0.8, 60.));
    (!points.is_empty()).then(|| Stroke { id: fresh(), tool, color: color(stroke.color()), width, points, ..Stroke::default() })
}

fn color(value: Option<u32>) -> String {
    let value = value.unwrap_or(0);
    let [red, green, blue, _] = value.to_le_bytes();
    if red.max(green).max(blue) < 48 { "auto".into() } else { format!("#{red:02x}{green:02x}{blue:02x}") }
}

#[cfg(test)]
mod tests {
    use super::color;

    #[test]
    fn reads_colors_backwards() {
        assert_eq!(color(Some(0x0080ff)), "#ff8000");
        assert_eq!(color(Some(0)), "auto");
        assert_eq!(color(None), "auto");
    }
}
