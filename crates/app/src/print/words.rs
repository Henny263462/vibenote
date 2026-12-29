use super::paper::{Paper, color, spot};
use gpui::{FontId, Hsla, LineLayout, Pixels, Point, WrapBoundary, point, px};
use krilla::geom::Transform;
use krilla::paint::{Fill, FillRule};
use krilla::text::{GlyphId, KrillaGlyph, TextDirection};

const LEAN: f32 = -0.21;

impl Paper<'_, '_> {
    pub fn write(&mut self, text: &str, line: &LineLayout, edges: &[WrapBoundary], inks: &[(usize, Hsla)], place: impl Fn(usize) -> Point<Pixels>) {
        let mut starts: Vec<usize> = line.runs.iter().flat_map(|run| run.glyphs.iter().map(|glyph| glyph.index)).collect();
        starts.sort_unstable();
        starts.dedup();
        let end = |index: usize| starts.get(starts.partition_point(|start| *start <= index)).copied().unwrap_or(text.len());
        let ink = |index: usize| inks.iter().find(|(end, _)| index < *end).or(inks.last()).map_or(gpui::black(), |(_, color)| *color);
        let letters = line.font_size.as_f32();
        let (mut row, mut shift) = (0, px(0.));
        for (run_ix, run) in line.runs.iter().enumerate() {
            let next_run = line.runs[run_ix + 1..].iter().find_map(|run| run.glyphs.iter().next()).map_or(line.width, |glyph| glyph.position.x);
            let mut list: Vec<KrillaGlyph> = Vec::new();
            let (mut start, mut paint) = (Point::default(), gpui::black());
            let count = run.glyphs.iter().count();
            let mut glyphs = run.glyphs.iter().enumerate().peekable();
            while let Some((glyph_ix, glyph)) = glyphs.next() {
                let turned = edges.get(row).is_some_and(|edge| edge.run_ix == run_ix && edge.glyph_ix == glyph_ix);
                let here = ink(glyph.index);
                if turned || here != paint {
                    self.flush(run.font_id, &mut list, start, paint, text, letters);
                }
                if turned {
                    (row, shift) = (row + 1, glyph.position.x);
                }
                if list.is_empty() {
                    start = place(row) + point(glyph.position.x - shift, px(0.));
                    paint = here;
                }
                let next = glyphs.peek().map_or(next_run, |(_, next)| next.position.x);
                let wide = if glyph_ix + 1 == count && next < glyph.position.x { px(0.) } else { next - glyph.position.x };
                list.push(KrillaGlyph {
                    glyph_id: GlyphId::new(glyph.id.0),
                    text_range: glyph.index..end(glyph.index),
                    x_advance: wide.as_f32() / letters,
                    x_offset: 0.,
                    y_offset: -glyph.position.y.as_f32() / letters,
                    y_advance: 0.,
                    location: None,
                });
            }
            self.flush(run.font_id, &mut list, start, paint, text, letters);
        }
    }

    fn flush(&mut self, id: FontId, list: &mut Vec<KrillaGlyph>, start: Point<Pixels>, ink: Hsla, text: &str, letters: f32) {
        let list = std::mem::take(list);
        let (Some(from), Some(to)) = (list.iter().map(|glyph| glyph.text_range.start).min(), list.iter().map(|glyph| glyph.text_range.end).max())
        else {
            return;
        };
        let part = text.get(from..to).unwrap_or_default();
        if part.trim().is_empty() {
            return;
        }
        let (paint, opacity) = color(ink);
        self.surface.set_stroke(None);
        self.surface.set_fill(Some(Fill { paint: paint.into(), opacity, rule: FillRule::NonZero }));
        match self.store.fonts.find(id, self.window.text_system()) {
            Some(cut) if cut.slant => {
                self.surface.push_transform(&Transform::from_row(1., 0., LEAN, 1., -LEAN * start.y.as_f32(), 0.));
                self.surface.draw_glyphs(spot(start), &list, cut.font, text, letters, false);
                self.surface.pop();
            }
            Some(cut) => self.surface.draw_glyphs(spot(start), &list, cut.font, text, letters, false),
            None => {
                let Some(font) = self.store.fonts.other(part) else { return };
                if !list.is_sorted_by_key(|glyph| glyph.text_range.start) {
                    return self.surface.draw_text(spot(start), font, letters, part, false, TextDirection::Auto);
                }
                let mut at = start;
                for (index, glyph) in list.iter().enumerate() {
                    if index == 0 || list[index - 1].text_range != glyph.text_range {
                        let letter = text.get(glyph.text_range.clone()).unwrap_or_default();
                        self.surface.draw_text(spot(at), font.clone(), letters, letter, false, TextDirection::Auto);
                    }
                    at.x += px(glyph.x_advance * letters);
                }
            }
        }
    }
}
