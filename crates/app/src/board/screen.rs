use super::hover::Over;
use super::{Board, Said, Tool};
use crate::pointer::{Phase, Sample, shield};
use crate::sheet::Act;
use crate::theme::{Colors, colors};
use crate::ui::widgets::{card, small_icon, split, tip};
use gpui::{
    AnyElement, Bounds, ContentMask, Context, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window, div, fill, point, prelude::*, px,
    size,
};
use std::time::{Duration, Instant};
use vibenote_core::markdown::Target;
use vibenote_core::model::{Item, Kind, Nib};
use vibenote_lang::t;

const TURN: f32 = 0.24;
const GLOW: Duration = Duration::from_millis(420);
const RED: u32 = 0xff3b30;

impl Board {
    pub(super) fn paint_show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let c = colors(cx);
        let Some(show) = &mut self.show else { return };
        if show.black {
            return window.paint_quad(fill(self.area, gpui::black()));
        }
        show.trail.retain(|spot| spot.1.elapsed() < GLOW);
        let past = if cx.reduce_motion() { 1. } else { (show.turned.elapsed().as_secs_f32() / TURN).min(1.) };
        let left = (1. - past).powi(3);
        let (way, slide, count, trails) = (show.way, show.slide, show.frames.len(), !show.trail.is_empty());
        let Some(frame) = show.frames.get(slide).copied() else { return };
        window.paint_quad(fill(self.area, c.panel));
        self.paint_paper(&c, window);
        let place = self.view.at;
        self.view.at[0] -= way * left * 46. / self.view.zoom;
        window.with_content_mask(Some(ContentMask { bounds: self.band(&frame) }), |window| {
            self.paint_head(&c, window, cx);
            let shown = |item: &&Item| item.kind != Kind::Ink && self.frame_of(item).meets(&frame);
            let mut items: Vec<Item> = self.page.layout.items.iter().filter(shown).cloned().collect();
            items.sort_by_key(|item| (item.kind == Kind::Text, item.z));
            for item in items.iter().filter(|item| item.kind != Kind::Text) {
                self.paint_thing(item, &c, window, cx);
            }
            self.paint_strokes(Nib::Marker, &c, window);
            for item in items.iter().filter(|item| item.kind == Kind::Text) {
                self.paint_text(item, &c, window, cx);
            }
            self.paint_strokes(Nib::Pen, &c, window);
        });
        self.view.at = place;
        if left > 0. && way != 0. {
            window.paint_quad(fill(self.area, c.panel.opacity(left.min(1.))));
        }
        let share = (slide + 1) as f32 / count as f32;
        let line = Bounds::new(point(self.area.left(), self.area.bottom() - px(3.)), size(self.area.size.width * share, px(3.)));
        window.paint_quad(fill(line, c.main));
        self.paint_laser(window);
        if left > 0. || trails {
            window.request_animation_frame();
        }
    }

    fn paint_laser(&self, window: &mut Window) {
        let Some(show) = &self.show else { return };
        let red = gpui::rgb(RED);
        let round = |at: Point<Pixels>, side: f32| Bounds::centered_at(at, size(px(side), px(side)));
        for two in show.trail.windows(2) {
            let by = two[1].0 - two[0].0;
            let far = by.x.as_f32().hypot(by.y.as_f32());
            let life = 1. - two[1].1.elapsed().as_secs_f32() / GLOW.as_secs_f32();
            if far > 400. || life <= 0. {
                continue;
            }
            let (steps, side) = ((far / 2.).ceil().max(1.) as usize, 2. + 6. * life);
            for step in 0..steps {
                let at = two[0].0 + by * (step as f32 / steps as f32);
                window.paint_quad(fill(round(at, side), red.opacity(0.35 * life)).corner_radii(px(side / 2.)));
            }
        }
        if show.laser && self.inside {
            for (side, light) in [(26., 0.18), (17., 0.35), (10., 1.)] {
                window.paint_quad(fill(round(self.mouse, side), red.opacity(light)).corner_radii(px(side / 2.)));
            }
            window.paint_quad(fill(round(self.mouse, 4.), gpui::white()).corner_radii(px(2.)));
        }
    }

    pub(super) fn show_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.mouse == event.position {
            return;
        }
        self.mouse = event.position;
        self.stir(cx);
        self.trace(event.position, false);
        self.over = match self.over_at(event.position, true) {
            Over::Link(target @ Target::Url(_)) => Over::Link(target),
            Over::Hot(id, act @ (Act::Chart(..) | Act::Turn(..) | Act::Fold(_) | Act::Sound(_))) => Over::Hot(id, act),
            _ => Over::Nothing,
        };
        self.feel_sound(cx);
    }

    fn trace(&mut self, at: Point<Pixels>, pen: bool) {
        if let Some(show) = self.show.as_mut().filter(|show| show.laser || pen) {
            show.trail.push((at, Instant::now()));
        }
    }

    pub(super) fn show_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.focus.clone();
        window.focus(&focus, cx);
        self.mouse = event.position;
        self.over = Over::Nothing;
        match (event.button, self.over_at(event.position, true)) {
            (MouseButton::Left, Over::Link(target @ Target::Url(_))) => cx.emit(Said::Follow(target, false)),
            (MouseButton::Left, Over::Hot(id, act @ (Act::Turn(..) | Act::Fold(_) | Act::Sound(_)))) => self.act(&id, act, event, cx),
            (MouseButton::Left, Over::Hot(id, act @ Act::Chart(nth, _))) if self.on_chart_button(&id, nth) => {
                self.over = Over::Hot(id.clone(), act.clone());
                self.act(&id, act, event, cx);
            }
            (MouseButton::Left | MouseButton::Navigate(gpui::NavigationDirection::Forward), _) => self.turn(true, cx),
            _ => self.turn(false, cx),
        }
    }

    pub(super) fn show_pen(&mut self, sample: Sample, cx: &mut Context<Self>) {
        self.mouse = sample.at;
        if sample.phase == Phase::Up && self.show.as_ref().is_some_and(|show| show.trail.len() < 4) {
            return self.turn(!sample.barrel && !sample.eraser, cx);
        }
        self.trace(sample.at, true);
        cx.notify();
    }

    pub(super) fn show_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let last = self.show.as_ref().map_or(0, |show| show.frames.len().saturating_sub(1));
        match key {
            "escape" | "f5" | "q" => return self.end_show(cx),
            "right" | "down" | "pagedown" | "space" | "enter" | "n" => self.turn(true, cx),
            "left" | "up" | "pageup" | "backspace" | "p" => self.turn(false, cx),
            "home" => self.leap(0, cx),
            "end" => self.leap(last, cx),
            "l" => self.flip_laser(cx),
            "b" | "." => self.flip_black(cx),
            _ => {}
        }
        cx.notify();
    }

    fn flip_laser(&mut self, cx: &mut Context<Self>) {
        if let Some(show) = &mut self.show {
            show.laser = !show.laser;
            show.trail.clear();
        }
        cx.notify();
    }

    fn flip_black(&mut self, cx: &mut Context<Self>) {
        if let Some(show) = &mut self.show {
            show.black = !show.black;
        }
        cx.notify();
    }

    pub(super) fn show_bar(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let show = self.show.as_ref().filter(|show| !show.rests())?;
        type Press = fn(&mut Board, &mut Context<Board>);
        let button =
            |id: &'static str, icon: &'static str, label: &'static str, keys: &'static str, on: bool, press: Press, cx: &mut Context<Self>| {
                let soft = c.soft;
                small_icon(id, icon, c)
                    .when(on, |button| button.bg(soft))
                    .tooltip(tip(label, keys))
                    .on_click(cx.listener(move |board, _, _, cx| press(board, cx)))
            };
        let bar = card(c)
            .relative()
            .occlude()
            .child(shield())
            .p(px(5.))
            .flex()
            .items_center()
            .gap(px(2.))
            .child(button("show-back", "left", t("Previous slide"), "←", false, |board, cx| board.turn(false, cx), cx))
            .child(div().px(px(8.)).text_size(px(13.)).text_color(c.mid).child(format!(
                "{} / {}",
                show.slide + 1,
                show.frames.len().max(show.slide + 1)
            )))
            .child(button("show-on", "right", t("Next slide"), "→", false, |board, cx| board.turn(true, cx), cx))
            .child(split(c))
            .child(button("show-laser", "target", t("Laser pointer"), "L", show.laser, Self::flip_laser, cx))
            .child(button("show-black", "moon", t("Black screen"), "B", show.black, Self::flip_black, cx))
            .child(split(c))
            .child(button("show-end", "x", t("End the presentation"), "Esc", false, Self::end_show, cx));
        Some(div().absolute().bottom(px(22.)).left_0().right_0().flex().justify_center().child(bar).into_any_element())
    }

    pub(super) fn show_hides(&self) -> bool {
        self.show.as_ref().is_some_and(|show| show.laser || show.black || show.rests()) && self.tool == Tool::Point
    }
}
