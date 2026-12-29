use super::{Deco, Sheet};
use crate::theme::Colors;
use gpui::{App, Bounds, Corners, Pixels, Point, SharedString, TextAlign, TransformationMatrix, Window, fill, outline, point, px, size};
use vibenote_core::markdown::Align;

pub fn icon(name: &str, area: Bounds<Pixels>, color: gpui::Hsla, window: &mut Window, cx: &App) {
    let path = SharedString::from(format!("icons/{name}.svg"));
    let _ = window.paint_svg(area, path, None, TransformationMatrix::unit(), color, cx);
}

pub type Drawn<'a> = dyn FnMut(&crate::chart::Figure, Bounds<Pixels>, &mut Window, &mut App) + 'a;

impl Sheet {
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        origin: Point<Pixels>,
        clip: Bounds<Pixels>,
        marks: &[(Bounds<Pixels>, gpui::Hsla)],
        c: &Colors,
        window: &mut Window,
        cx: &mut App,
        chart: &mut Drawn,
    ) {
        let seen = |area: Bounds<Pixels>| area.origin.y + origin.y < clip.bottom() && area.bottom() + origin.y > clip.top();
        for deco in self.decos.iter().filter(|deco| seen(deco.area())) {
            let area = deco.area() + origin;
            match deco {
                Deco::Fill { color, round, .. } => window.paint_quad(fill(area, *color).corner_radii(*round)),
                Deco::Frame { color, round, .. } => window.paint_quad(outline(area, *color, gpui::BorderStyle::Solid).corner_radii(*round)),
                Deco::Label { line, at, high } => {
                    let _ = line.paint(*at + origin, *high, TextAlign::Left, None, window, cx);
                }
                Deco::Check { state, .. } => check(area, *state, c, window, cx),
                Deco::Picture { image, .. } => {
                    let _ = window.paint_image(area, area, Corners::all(px(4.)), image.clone(), 0, false);
                }
                Deco::Icon { name, color, .. } => icon(name, area, *color, window, cx),
                Deco::Chart { figure, .. } => chart(figure, area, window, cx),
                Deco::Hot { .. } => {}
            }
        }
        for (area, color) in marks.iter().filter(|(area, _)| seen(*area)) {
            window.paint_quad(fill(*area + origin, *color));
        }
        for chunk in self.chunks.iter().filter(|chunk| seen(chunk.area)) {
            let Some(text) = &chunk.text else { continue };
            let at = chunk.area.origin + origin;
            for (range, color) in &text.chips {
                for area in text.bars(range.clone(), px(0.)) {
                    let edge = (area.size.height * 0.09).round();
                    let area = Bounds::new(at + area.origin + point(-edge, edge), area.size + size(edge * 2., -edge * 2.));
                    window.paint_quad(fill(area, *color).corner_radii(edge * 2.));
                }
            }
            let way = match text.align {
                Align::Left => TextAlign::Left,
                Align::Center => TextAlign::Center,
                Align::Right => TextAlign::Right,
            };
            let _ = text.line.paint(at, text.high, way, (text.align != Align::Left).then(|| Bounds::new(at, text.size)), window, cx);
            let thin = px(1.);
            for rule in &text.rules {
                for area in text.bars(rule.range.clone(), px(0.)) {
                    let base = (text.high - text.line.ascent() - text.line.descent()) / 2. + text.line.ascent();
                    let down = if rule.struck { base - text.line.ascent() * 0.3 } else { base + text.line.descent() * 0.6 };
                    window.paint_quad(fill(Bounds::new(at + area.origin + point(px(0.), down), size(area.size.width, thin)), rule.color));
                }
            }
            for (shown, image, area, drop) in &text.formulas {
                let spot = text.spot(*shown);
                let base = (text.high - text.line.ascent() - text.line.descent()) / 2. + text.line.ascent();
                let area = Bounds::new(at + spot + point(px(0.), base - area.height + *drop), *area);
                let _ = window.paint_image(area, area, Corners::default(), image.clone(), 0, false);
            }
        }
    }
}

fn check(area: Bounds<Pixels>, state: char, c: &Colors, window: &mut Window, cx: &App) {
    let round = area.size.width * 0.28;
    if state == ' ' {
        return window.paint_quad(outline(area, c.track, gpui::BorderStyle::Solid).corner_radii(round));
    }
    let (color, name) = match state {
        'x' | 'X' => (c.main, "check"),
        '-' => (c.track, "min"),
        '!' => (c.danger, "warn"),
        _ => (c.track, "more"),
    };
    window.paint_quad(fill(area, color).corner_radii(round));
    let inner = area.size.width * 0.72;
    let gap = (area.size.width - inner) / 2.;
    icon(name, Bounds::new(area.origin + point(gap, gap), size(inner, inner)), c.on_main, window, cx);
}
