use super::brush::{Brush, Ink};
use gpui::{Bounds, BoxShadow, Corners, Hsla, Pixels, Point, ShapedLine, outline, point, px, size};

pub struct Row {
    pub color: Hsla,
    pub value: String,
    pub name: String,
}

impl Brush<'_> {
    pub fn tip(&mut self, title: &str, rows: &[Row], at: Point<Pixels>) {
        let seen = self.live.seen;
        if seen <= 0.02 || rows.is_empty() {
            return;
        }
        let fade = |color: Hsla| color.opacity(color.a * seen);
        let strong = Ink { size: 12.5, weight: 650., color: fade(self.c.text.into()) };
        let quiet = Ink { size: 12., weight: 400., color: fade(self.c.mid.into()) };
        let head = self.fitting(title, Ink { size: 11.5, color: fade(self.c.low.into()), ..quiet }, self.px(230.));
        let lines: Vec<(ShapedLine, ShapedLine, Hsla)> =
            rows.iter().map(|row| (self.line(&row.value, strong), self.fitting(&row.name, quiet, self.px(150.)), fade(row.color))).collect();
        let (pad, step, key, gap) = (self.px(10.), self.px(19.), self.px(18.), self.px(7.));
        let most = lines.iter().map(|(value, ..)| value.width()).fold(px(0.), Pixels::max);
        let wide = lines.iter().map(|(_, name, _)| key + most + gap + name.width()).fold(head.width(), Pixels::max) + pad * 2.;
        let top = if title.is_empty() { px(0.) } else { step };
        let high = top + step * lines.len() as f32 + pad * 1.4;
        let at = self.live.glide(at);
        let mut left = at.x + self.px(14.);
        if left + wide > self.area.right() - self.px(6.) {
            left = at.x - self.px(14.) - wide;
        }
        let left = left.max(self.area.left() + self.px(6.));
        let top_most = (self.area.bottom() - high - self.px(6.)).max(self.area.top() + self.px(6.));
        let place = point(left, (at.y - high / 2.).clamp(self.area.top() + self.px(6.), top_most));
        let area = Bounds::new(place, size(wide, high));
        let round = Corners::all(self.px(8.));
        let shadow = BoxShadow {
            color: gpui::black().opacity(if self.c.dark { 0.45 } else { 0.16 } * seen),
            offset: point(px(0.), self.px(4.)),
            blur_radius: self.px(14.),
            spread_radius: px(0.),
            inset: false,
        };
        self.window.paint_drop_shadows(area, round, &[shadow]);
        self.rect(area, fade(self.c.panel.into()), round);
        self.window.paint_quad(outline(area, fade(self.c.track.into()), gpui::BorderStyle::Solid).corner_radii(round));
        let mut y = place.y + pad * 0.7 + step / 2.;
        if !title.is_empty() {
            self.write(&head, point(place.x + pad, y), 0.);
            y += step;
        }
        for (value, name, color) in lines {
            let mark = Bounds::new(point(place.x + pad, y - self.px(1.5)), size(self.px(12.), self.px(3.)));
            self.rect(mark, color, Corners::all(self.px(1.5)));
            self.write(&value, point(place.x + pad + key + most, y), 1.);
            self.write(&name, point(place.x + pad + key + most + gap, y), 0.);
            y += step;
        }
    }
}
