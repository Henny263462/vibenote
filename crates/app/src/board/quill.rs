use super::mixer::{Track, knob};
use super::pens::PALETTE;
use super::strokes::{color_of, shade};
use super::{Board, Tool};
use crate::saved::Quill;
use crate::theme::Colors;
use crate::ui::widgets::{card, choice, choices, icon, split, tip, tool_button};
use gpui::{Context, Div, FillOptions, FillRule, PathBuilder, PathStyle, Stateful, canvas, div, fill, point, prelude::*, px, size};
use vibenote_core::ink::outlines;
use vibenote_core::model::{Nib, Stroke};
use vibenote_lang::t;

pub const MOST: usize = 12;
const WIDE: f32 = 316.;

fn span(nib: Nib) -> (f32, f32) {
    if nib == Nib::Marker { (4., 60.) } else { (0.5, 14.) }
}

fn width_at(nib: Nib, part: f32) -> f32 {
    let (least, most) = span(nib);
    let width = least + (most - least) * part * part;
    if nib == Nib::Marker { width.round() } else { (width * 4.).round() / 4. }
}

fn part_of(nib: Nib, width: f32) -> f32 {
    let (least, most) = span(nib);
    ((width - least) / (most - least)).clamp(0., 1.).sqrt()
}

impl Board {
    pub(super) fn quill_now(&self, cx: &Context<Self>) -> Option<Quill> {
        let saved = &self.book.read(cx).saved;
        saved.quills.get(saved.quill).cloned()
    }

    pub(super) fn set_quill(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Quill)) {
        self.book.update(cx, |book, cx| {
            book.set(cx, |saved| {
                if let Some(quill) = saved.quills.get_mut(saved.quill) {
                    change(quill);
                }
            });
        });
    }

    pub(super) fn set_width(&mut self, part: f32, cx: &mut Context<Self>) {
        self.set_quill(cx, |quill| quill.width = width_at(quill.nib, part));
    }

    pub(super) fn copy_quill(&mut self, cx: &mut Context<Self>) {
        self.book.update(cx, |book, cx| {
            book.set(cx, |saved| {
                let new = saved.quills.get(saved.quill).cloned().unwrap_or_default();
                let place = (saved.quill + 1).min(saved.quills.len());
                saved.quills.insert(place, new);
                saved.quill = place;
            });
        });
        self.choose(Tool::Pen, cx);
        self.pop = Some(super::strip::Pop::Quill);
    }

    fn drop_quill(&mut self, cx: &mut Context<Self>) {
        self.pop = None;
        self.book.update(cx, |book, cx| {
            book.set(cx, |saved| {
                if saved.quills.len() > 1 {
                    saved.quills.remove(saved.quill);
                    saved.quill = saved.quill.min(saved.quills.len() - 1);
                }
            });
        });
    }

    pub(super) fn move_quill(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.book.update(cx, |book, cx| {
            book.set(cx, |saved| {
                if from >= saved.quills.len() || to >= saved.quills.len() {
                    return;
                }
                let moved = saved.quills.remove(from);
                saved.quills.insert(to, moved);
                saved.quill = match saved.quill {
                    now if now == from => to,
                    now if from < now && now <= to => now - 1,
                    now if to <= now && now < from => now + 1,
                    now => now,
                };
            });
        });
    }

    fn sample(&self, quill: &Quill, c: &Colors) -> impl IntoElement + use<> {
        let points = (0..=60).map(|step| {
            let share = step as f32 / 60.;
            let press = if quill.press { 0.18 + 0.75 * (share * std::f32::consts::PI).sin() } else { 0.5 };
            [22. + 256. * share, 26. - 9. * (share * std::f32::consts::TAU * 1.5).sin(), press]
        });
        let stroke = Stroke { tool: quill.nib, color: quill.color.clone(), width: quill.width, points: points.collect(), ..Stroke::default() };
        let (parts, color, back) = (outlines(&stroke), shade(&stroke, c), c.bg);
        let draw = move |area: gpui::Bounds<gpui::Pixels>, _: (), window: &mut gpui::Window, _: &mut gpui::App| {
            window.paint_quad(fill(area, back).corner_radii(px(8.)));
            let options = FillOptions { fill_rule: FillRule::NonZero };
            let mut path = PathBuilder::fill().with_style(PathStyle::Fill(options));
            for spots in &parts {
                let mut spots = spots.iter().map(|spot| area.origin + point(px(spot[0]), px(spot[1])));
                let Some(first) = spots.next() else { continue };
                path.move_to(first);
                spots.for_each(|spot| path.line_to(spot));
                path.close();
            }
            if let Ok(path) = path.build() {
                window.with_content_mask(Some(gpui::ContentMask { bounds: area }), |window| window.paint_path(path, color));
            }
        };
        canvas(|_, _, _| (), draw).w_full().h(px(52.))
    }

    fn paints(&self, quill: &Quill, c: &Colors, cx: &mut Context<Self>) -> Div {
        let own = !PALETTE.contains(&quill.color.as_str());
        let dots = PALETTE.iter().copied().enumerate().map(|(index, color)| {
            paint_dot(("ink", index), color_of(color, c), quill.color == color, c).on_click(cx.listener(move |board, _, _, cx| {
                board.mix = None;
                board.set_quill(cx, |quill| quill.color = color.into());
            }))
        });
        let dots: Vec<_> = dots.collect();
        let more = paint_dot(("ink", PALETTE.len()), if own { color_of(&quill.color, c) } else { c.hover.into() }, own, c)
            .tooltip(tip(t("Own color"), ""))
            .child(div().absolute().inset_0().flex().items_center().justify_center().child(icon(
                if self.mix.is_some() { "up" } else { "palette" },
                12.,
                if own { gpui::white() } else { c.mid.into() },
            )))
            .on_click(cx.listener(|board, _, _, cx| board.open_mixer(cx)));
        div().flex().justify_between().children(dots).child(more)
    }

    pub(super) fn quill_card(&self, quill: &Quill, index: usize, count: usize, c: &Colors, cx: &mut Context<Self>) -> Div {
        let nib = |nib: Nib, width: f32, title: &'static str, cx: &mut Context<Self>| {
            choice(title, quill.nib == nib, c).on_click(cx.listener(move |board, _, _, cx| {
                board.set_quill(cx, |quill| {
                    if quill.nib != nib {
                        (quill.nib, quill.width) = (nib, width);
                    }
                });
            }))
        };
        let kinds = choices(c).child(nib(Nib::Pen, 2.5, t("Pen"), cx)).child(nib(Nib::Marker, 18., t("Highlighter"), cx));
        let press = quill.press;
        let force = div()
            .id("quill-press")
            .h(px(26.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(12.5))
            .text_color(if press { c.text } else { c.low })
            .child(
                div()
                    .size(px(15.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if press { c.main } else { c.line })
                    .when(press, |mark| mark.bg(c.main).child(icon("check", 11., gpui::white()))),
            )
            .child(t("Pressure"))
            .tooltip(tip(if press { t("Pressure changes the width") } else { t("Always the same width") }, ""))
            .on_click(cx.listener(move |board, _, _, cx| board.set_quill(cx, |quill| quill.press = !press)));
        let (part, line, main) = (part_of(quill.nib, quill.width), c.track, c.main);
        let slider = self.track(Track::Width, 20., cx, move |area, window| {
            let middle = area.center().y;
            let bar = |wide: gpui::Pixels| gpui::Bounds::new(point(area.left(), middle - px(2.)), size(wide, px(4.)));
            window.paint_quad(fill(bar(area.size.width), line).corner_radii(px(2.)));
            window.paint_quad(fill(bar(area.size.width * part), main).corner_radii(px(2.)));
            knob(point(area.left() + area.size.width * part, middle), main.into(), window);
        });
        let shown = vibenote_core::calc::show(quill.width as f64, vibenote_lang::code() == "de");
        let label = |text: &'static str| div().flex_none().text_size(px(12.5)).text_color(c.mid).child(text);
        let width = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(label(t("Width")))
            .child(div().flex_1().child(slider))
            .child(div().w(px(32.)).flex_none().text_size(px(12.5)).text_color(c.text).text_right().child(shown));
        let act = |id: &'static str, icon: &str, title: &'static str| tool_button(id, icon, false, c).tooltip(tip(title, ""));
        let hover = c.hover;
        let delete = div()
            .id("quill-less")
            .h(px(30.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .text_size(px(13.))
            .text_color(c.danger)
            .child(icon("trash", 15., c.danger))
            .child(t("Delete"))
            .on_click(cx.listener(|board, _, _, cx| board.drop_quill(cx)));
        let foot = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .when(index > 0, |row| {
                row.child(
                    act("quill-left", "left", t("Move left")).on_click(cx.listener(move |board, _, _, cx| board.move_quill(index, index - 1, cx))),
                )
            })
            .when(index + 1 < count, |row| {
                row.child(
                    act("quill-right", "right", t("Move right")).on_click(cx.listener(move |board, _, _, cx| board.move_quill(index, index + 1, cx))),
                )
            })
            .when(count < MOST, |row| {
                row.child(act("quill-twin", "copy", t("Duplicate")).on_click(cx.listener(|board, _, _, cx| board.copy_quill(cx))))
            })
            .child(div().flex_1())
            .when(count > 1, |row| row.child(delete));
        card(c)
            .w(px(WIDE))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.sample(quill, c))
            .child(div().flex().items_center().child(kinds).child(div().flex_1()).when(quill.nib == Nib::Pen, |row| row.child(force)))
            .child(self.paints(quill, c, cx))
            .children(self.mix.map(|mix| self.mixer(mix, c, cx)))
            .child(width)
            .child(div().w_full().child(split(c).w_full().h(px(1.)).mx_0()))
            .child(foot)
    }
}

pub fn paint_dot(id: (&'static str, usize), color: gpui::Hsla, on: bool, c: &Colors) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex_none()
        .size(px(22.))
        .p(px(2.))
        .rounded_full()
        .border_2()
        .border_color(if on { c.main.into() } else { gpui::transparent_black() })
        .cursor_pointer()
        .child(div().size_full().rounded_full().bg(color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_width_on_the_slider() {
        for (nib, width) in [(Nib::Pen, 0.5), (Nib::Pen, 2.5), (Nib::Pen, 14.), (Nib::Marker, 18.), (Nib::Marker, 60.)] {
            assert_eq!(width_at(nib, part_of(nib, width)), width);
        }
    }
}
