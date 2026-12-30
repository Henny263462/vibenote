use super::others::LABEL;
use crate::board::Board;
use crate::cloud::{Person, cloud};
use crate::sheet::face;
use crate::theme::Colors;
use crate::ui::widgets::{icon, tip};
use gpui::{
    AnyElement, App, Bounds, Context, FontWeight, Pixels, Point, Rgba, SharedString, TextAlign, TextRun, Window, div, fill, point, prelude::*, px,
    rgb, size,
};
use vibenote_lang::t;

const TINTS: [u32; 8] = [0x0b7bdc, 0xd13d6b, 0x2b8a4b, 0x8250c4, 0x0d8a86, 0xc2410c, 0x5b63d3, 0x9a5b13];

fn tint(person: &Person) -> Rgba {
    rgb(TINTS[person.nth % TINTS.len()])
}

fn flag(name: &str, color: Rgba, at: Point<Pixels>, letters: f32, window: &mut Window, cx: &mut App) {
    let font = gpui::Font { weight: FontWeight::SEMIBOLD, ..face(false) };
    let run = TextRun { len: name.len(), font, color: gpui::white(), background_color: None, underline: None, strikethrough: None };
    let system = window.text_system().clone();
    let line = system.shape_line(SharedString::from(name.to_string()), px(letters), &[run], None);
    let (gap, high) = (px(letters * 0.45), px(letters * 1.55));
    let area = Bounds::new(at - point(px(1.), high), size(line.width + gap * 2., high));
    let round = px(letters * 0.35);
    window.paint_quad(fill(area, color).corner_radii(gpui::Corners { bottom_left: px(0.), ..gpui::Corners::all(round) }));
    let _ = line.paint(area.origin + point(gap, px(0.)), high, TextAlign::Left, None, window, cx);
}

impl Board {
    pub(in crate::board) fn paint_others(&self, c: &Colors, window: &mut Window, cx: &mut App) {
        let Some(live) = &self.live else { return };
        let z = self.view.zoom;
        for other in self.others.all.values() {
            let person = cloud(cx).read(cx).person(&live.space, other.user);
            let color = tint(&person);
            if let Some(ink) = other.ink.as_ref().filter(|ink| !self.page.strokes.iter().any(|stroke| stroke.id == ink.id)) {
                self.paint_stroke(ink, c, window);
                if let Some(end) = ink.points.last() {
                    flag(&person.name, color, self.dot([end[0], end[1]]) + point(px(8.), px(-6.)), 11.5, window, cx);
                }
            }
            let Some((src, anchor, head)) = &other.at else { continue };
            let Some((item, laid)) = self.item_of(src).and_then(|item| Some((item, self.sheets.get(&item.id)?))) else { continue };
            let Some(text) = self.page.texts.get(src) else { continue };
            let (anchor, head) = (text.floor_char_boundary(*anchor), text.floor_char_boundary(*head));
            let origin = self.dot([item.x, item.y]);
            for area in laid.sheet.rects(anchor.min(head)..anchor.max(head)).into_iter().filter(|_| anchor != head) {
                window.paint_quad(fill(Bounds::new(area.origin + origin, area.size), color.opacity(0.22)));
            }
            let caret = laid.sheet.caret(head);
            let bar = Bounds::new(caret.origin + origin - point(px(1.), px(0.)), size(px(2.), caret.size.height));
            window.paint_quad(fill(bar, color).corner_radii(px(1.)));
            if other.moved.elapsed() < LABEL {
                flag(&person.name, color, bar.origin + point(px(1.), px(2.)), (11.5 * z).clamp(10., 14.), window, cx);
            } else {
                let knob = Bounds::centered_at(bar.origin + point(px(1.), px(0.)), size(px(7.), px(7.)));
                window.paint_quad(fill(knob, color).corner_radii(px(2.)));
            }
        }
    }

    pub(in crate::board) fn crowd(&self, c: &Colors, cx: &Context<Self>) -> Option<AnyElement> {
        let shelf = cloud(cx).read(cx);
        let mut people: Vec<Person> = Vec::new();
        for other in self.others.all.values() {
            let person = self.live.as_ref().map(|live| shelf.person(&live.space, other.user))?;
            if !people.contains(&person) {
                people.push(person);
            }
        }
        let barred = self.is_barred(cx);
        if people.is_empty() && !barred {
            return None;
        }
        let round = |(index, person): (usize, &Person)| {
            let first: String = person.name.chars().find(|letter| letter.is_alphanumeric()).unwrap_or('?').to_uppercase().collect();
            div()
                .id(("person", index))
                .size(px(26.))
                .when(index > 0, |round| round.ml(px(-6.)))
                .rounded_full()
                .border_2()
                .border_color(c.panel)
                .bg(tint(person))
                .flex()
                .items_center()
                .justify_center()
                .text_color(gpui::white())
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(first)
                .tooltip(tip(person.name.clone(), ""))
        };
        let lock = div()
            .id("barred")
            .h(px(26.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded_full()
            .bg(c.hover)
            .text_color(c.mid)
            .text_size(px(12.5))
            .child(icon("lock", 13., c.mid))
            .child(t("Read only"))
            .tooltip(tip(t("The owner of this notebook lets you read, but not change anything."), ""));
        let top = if self.find.is_some() { 62. } else { 12. };
        let row = div().absolute().top(px(top)).right(px(16.)).flex().items_center().gap(px(8.));
        Some(row.when(barred, |row| row.child(lock)).child(div().flex().children(people.iter().take(8).enumerate().map(round))).into_any_element())
    }
}
