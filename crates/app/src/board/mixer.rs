use super::Board;
use crate::theme::Colors;
use crate::tones::{code, hsv, tone};
use gpui::{
    Bounds, Context, Div, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, outline, point, prelude::*, px, size,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Track {
    Shade,
    Hue,
    Width,
}

const KNOB: f32 = 14.;

impl Board {
    fn slide(&mut self, track: Track, part: [f32; 2], cx: &mut Context<Self>) {
        if track == Track::Width {
            return self.set_width(part[0], cx);
        }
        let Some([hue, full, bright]) = self.mix else { return };
        let mix = if track == Track::Hue { [part[0].min(0.999), full, bright] } else { [hue, part[0], 1. - part[1]] };
        self.mix = Some(mix);
        self.set_quill(cx, |quill| quill.color = code(tone(mix)));
    }

    pub(super) fn track<F: Fn(Bounds<Pixels>, &mut Window) + 'static>(
        &self,
        track: Track,
        high: f32,
        cx: &mut Context<Self>,
        paint: F,
    ) -> impl IntoElement + use<F> {
        let entity = cx.entity();
        let draw = move |area: Bounds<Pixels>, _: (), window: &mut Window, _: &mut gpui::App| {
            paint(area, window);
            let part = move |at: gpui::Point<Pixels>| {
                [(at.x - area.left()) / area.size.width, (at.y - area.top()) / area.size.height].map(|part| part.clamp(0., 1.))
            };
            let board = entity.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                if phase.bubble() && event.button == MouseButton::Left && area.contains(&event.position) {
                    cx.stop_propagation();
                    board.update(cx, |board, cx| {
                        board.held = Some(track);
                        board.slide(track, part(event.position), cx);
                    });
                }
            });
            let board = entity.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.capture() && board.read(cx).held == Some(track) {
                    cx.stop_propagation();
                    board.update(cx, |board, cx| board.slide(track, part(event.position), cx));
                }
            });
            let board = entity.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.capture() && board.read(cx).held == Some(track) {
                    board.update(cx, |board, _| board.held = None);
                }
            });
        };
        canvas(|_, _, _| (), draw).w_full().h(px(high)).cursor_pointer()
    }

    pub(super) fn mixer(&self, [hue, full, bright]: [f32; 3], c: &Colors, cx: &mut Context<Self>) -> Div {
        let (now, base): (Hsla, Hsla) = (tone([hue, full, bright]).into(), tone([hue, 1., 1.]).into());
        let shade = self.track(Track::Shade, 110., cx, move |area, window| {
            let across = linear_gradient(90., linear_color_stop(gpui::white(), 0.), linear_color_stop(base, 1.));
            let down = linear_gradient(180., linear_color_stop(gpui::black().opacity(0.), 0.), linear_color_stop(gpui::black(), 1.));
            window.paint_quad(fill(area, across).corner_radii(px(7.)));
            window.paint_quad(fill(area, down).corner_radii(px(7.)));
            knob(area.origin + point(area.size.width * full, area.size.height * (1. - bright)), now, window);
        });
        let bar = self.track(Track::Hue, KNOB, cx, move |area, window| {
            let step = area.size.width / 6.;
            for index in 0..6 {
                let ends = [index, index + 1].map(|index| Hsla::from(tone([index as f32 / 6., 1., 1.])));
                let part = Bounds::new(area.origin + point(step * index as f32, px(2.)), size(step + px(0.5), px(KNOB - 4.)));
                window.paint_quad(fill(part, linear_gradient(90., linear_color_stop(ends[0], 0.), linear_color_stop(ends[1], 1.))));
            }
            knob(area.origin + point(area.size.width * hue, px(KNOB / 2.)), base, window);
        });
        div().p(px(2.)).flex().flex_col().gap(px(8.)).text_color(c.mid).child(shade).child(bar)
    }

    pub(super) fn open_mixer(&mut self, cx: &mut Context<Self>) {
        let color = self.quill_now(cx).map(|quill| quill.color).unwrap_or_default();
        self.mix = if self.mix.is_some() { None } else { Some(gpui::Rgba::try_from(color.as_str()).map_or([0.6, 0.7, 0.8], hsv)) };
        cx.notify();
    }
}

pub fn knob(at: gpui::Point<Pixels>, color: Hsla, window: &mut Window) {
    let area = Bounds::centered_at(at, size(px(KNOB), px(KNOB)));
    window.paint_quad(fill(area, color).corner_radii(px(KNOB / 2.)));
    window.paint_quad(outline(area.dilate(px(1.)), gpui::black().opacity(0.25), gpui::BorderStyle::Solid).corner_radii(px(KNOB / 2. + 1.)));
    window.paint_quad(outline(area, gpui::white(), gpui::BorderStyle::Solid).border_widths(px(2.)).corner_radii(px(KNOB / 2.)));
}
