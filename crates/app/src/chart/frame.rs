use super::brush::{Brush, Ink};
use super::{Figure, Live};
use crate::theme::Colors;
use gpui::{App, Bounds, Corners, Pixels, Point, Window, outline, point, px, size};
use vibenote_core::chart::{Data, Kind, Trait};
use vibenote_lang::t;

impl Figure {
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        area: Bounds<Pixels>,
        live: &mut Live,
        mouse: Option<Point<Pixels>>,
        scale: f32,
        c: &Colors,
        window: &mut Window,
        cx: &mut App,
    ) {
        live.begin(self, cx.reduce_motion());
        let mut brush = Brush { figure: self, live, area, mouse, c: *c, scale, window, cx };
        brush.window.paint_quad(outline(area, c.line, gpui::BorderStyle::Solid).corner_radii(px(10. * scale)));
        match self.data.as_ref().filter(|data| !data.is_empty()) {
            Some(data) => brush.whole(data),
            None => brush.blank(),
        }
        if brush.live.moves {
            brush.window.request_animation_frame();
        }
    }
}

impl Brush<'_> {
    fn blank(&mut self) {
        let wanted = &self.figure.plan.table;
        let text = if self.figure.data.is_some() {
            t("This table has no numbers for a chart yet").to_string()
        } else if wanted.is_empty() {
            t("Write a table above the chart, then its numbers appear here").to_string()
        } else {
            vibenote_lang::tf("There is no table named {} on this page", &[wanted])
        };
        let line = self.fitting(&text, Ink { size: 13., ..self.low() }, self.area.size.width - self.px(60.));
        self.write(&line, self.area.center(), 0.5);
        self.gear();
    }

    fn whole(&mut self, data: &Data) {
        let pad = self.px(16.);
        let mut plot = Bounds::from_corners(self.area.origin + point(pad, self.px(14.)), self.area.bottom_right() - point(pad, self.px(12.)));
        let drop = |plot: &mut Bounds<Pixels>, by: Pixels| {
            plot.origin.y += by;
            plot.size.height -= by;
        };
        if !self.figure.plan.title.is_empty() {
            let ink = Ink { size: 14.5, weight: 650., color: self.c.text.into() };
            let line = self.fitting(&self.figure.plan.title, ink, self.area.size.width - pad * 2. - self.px(30.));
            self.write(&line, point(self.area.left() + pad, self.area.top() + self.px(24.)), 0.);
            drop(&mut plot, self.px(28.));
        }
        let names: Vec<&str> = if self.figure.plan.kind.is_round() {
            data.labels.iter().map(String::as_str).collect()
        } else {
            data.series.iter().map(|series| series.name.as_str()).collect()
        };
        let plain = self.figure.plan.has(Trait::Plain) || names.len() < 2;
        self.live.legend.clear();
        if !plain {
            let high = self.legend(&names, plot);
            drop(&mut plot, high);
        }
        let over = self.mouse.and_then(|mouse| self.live.legend.iter().find(|entry| entry.0.contains(&mouse)).map(|entry| entry.1));
        match self.figure.plan.kind {
            Kind::Pie | Kind::Donut => self.pie(data, plot, over),
            Kind::Radar => self.net(data, plot, over),
            _ => self.cross(data, plot, over),
        }
        self.gear();
    }

    fn legend(&mut self, names: &[&str], plot: Bounds<Pixels>) -> Pixels {
        let (row, gap) = (self.px(22.), self.px(14.));
        let mut at = point(plot.left(), plot.top() + row / 2.);
        for (index, name) in names.iter().enumerate() {
            let hidden = self.live.is_hidden(index);
            let color = if hidden { self.c.faint } else { self.c.mid };
            let line = self.fitting(name, Ink { size: 12., weight: 450., color: color.into() }, self.px(170.));
            let wide = self.px(17.) + line.width();
            let room = plot.right() - if at.y < plot.top() + row && self.figure.plan.title.is_empty() { self.px(28.) } else { px(0.) };
            if at.x + wide > room && at.x > plot.left() {
                at = point(plot.left(), at.y + row);
            }
            let line_like = matches!(self.figure.plan.kind, Kind::Line);
            let mark = if line_like { size(self.px(12.), self.px(3.)) } else { size(self.px(10.), self.px(10.)) };
            let ink = if hidden { self.c.track.into() } else { self.color(index) };
            let place = point(at.x + (self.px(12.) - mark.width) / 2., at.y - mark.height / 2.);
            self.rect(Bounds::new(place, mark), ink, Corners::all(if line_like { self.px(1.5) } else { self.px(3.) }));
            self.write(&line, point(at.x + self.px(17.), at.y), 0.);
            if hidden {
                let strike = Bounds::new(point(at.x + self.px(17.), at.y), size(line.width(), px(1.)));
                self.rect(strike, self.c.faint.into(), Corners::default());
            }
            let hit = Bounds::new(point(at.x - gap / 2., at.y - row / 2.), size(wide + gap, row));
            self.live.legend.push((hit, index));
            at.x += wide + gap;
        }
        at.y + row / 2. - plot.top() + self.px(8.)
    }

    fn gear(&mut self) {
        if self.live.stage {
            self.live.gear = Bounds::default();
            return;
        }
        let side = self.px(26.);
        let area = Bounds::new(point(self.area.right() - side - self.px(8.), self.area.top() + self.px(8.)), size(side, side));
        self.live.gear = area;
        let Some(mouse) = self.mouse else { return };
        let on = area.contains(&mouse);
        self.rect(area, if on { self.c.hover } else { self.c.panel }.into(), Corners::all(self.px(7.)));
        let inner = self.px(15.);
        let color = if on { self.c.text } else { self.c.low };
        crate::sheet::icon("gear", Bounds::centered_at(area.center(), size(inner, inner)), color.into(), self.window, self.cx);
    }
}
