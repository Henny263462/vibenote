use super::edit::{DATE, TITLE};
use super::hover::Over;
use super::{Board, Drag, Tool};
use crate::canvas::Screen;
use crate::sheet::{Act, Alive, Card, badge, face, size_of};
use crate::theme::{Colors, colors};
use gpui::{App, Bounds, Context, Corners, Pixels, Point, SharedString, TextAlign, TextRun, Window, fill, outline, point, px, size};
use vibenote_core::ink::Frame;
use vibenote_core::model::{Item, Kind, Nib, Paper};
use vibenote_lang::{t, tf};

impl Board {
    pub(super) fn paint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show.is_some() {
            return self.paint_show(window, cx);
        }
        let c = colors(cx);
        window.paint_quad(fill(self.area, c.panel));
        self.paint_paper(&c, window);
        self.paint_head(&c, window, cx);
        let seen = self.seen();
        let mut items: Vec<Item> =
            self.page.layout.items.iter().filter(|item| item.kind != Kind::Ink && self.frame_of(item).meets(&seen)).cloned().collect();
        items.sort_by_key(|item| (item.kind == Kind::Text, item.z));
        let texts = items.partition_point(|item| item.kind != Kind::Text);
        for item in &items[..texts] {
            self.paint_thing(item, &c, window, cx);
        }
        for (area, color) in self.heard_marks(c.soft.into()) {
            window.paint_quad(fill(area, color).corner_radii(px(6.)));
        }
        self.paint_strokes(Nib::Marker, &c, window);
        for item in &items[texts..] {
            self.paint_text(item, &c, window, cx);
        }
        self.paint_strokes(Nib::Pen, &c, window);
        self.paint_guide(&c, window, cx);
        self.paint_drag(&c, window);
        self.paint_mark(&c, window, cx);
        self.paint_picked(&c, window);
        self.paint_others(&c, window, cx);
        self.paint_caret(&c, window);
    }

    pub fn screen(&self, frame: &Frame) -> Bounds<Pixels> {
        Bounds::from_corners(self.dot([frame.left, frame.top]), self.dot([frame.right, frame.bottom]))
    }

    pub(super) fn paint_paper(&self, c: &Colors, window: &mut Window) {
        let paper = self.page.layout.background;
        let mut step = 24.;
        while step * self.view.zoom < 13. {
            step *= 2.;
        }
        let seen = self.seen();
        let marks = |from: f32, to: f32| {
            let first = (from / step).floor() as i32;
            (first..=(to / step).ceil() as i32).map(move |index| index as f32 * step)
        };
        let across = |y: f32| Bounds::new(point(self.area.left(), self.dot([0., y]).y.round()), size(self.area.size.width, px(1.)));
        window.paint_layer(|window| match paper {
            Paper::Lines => marks(seen.top.max(0.), seen.bottom).for_each(|y| window.paint_quad(fill(across(y), c.line))),
            Paper::Grid => {
                marks(seen.top, seen.bottom).for_each(|y| window.paint_quad(fill(across(y), c.grid)));
                marks(seen.left, seen.right).for_each(|x| {
                    let at = point(self.dot([x, 0.]).x.round(), self.area.top());
                    window.paint_quad(fill(Bounds::new(at, size(px(1.), self.area.size.height)), c.grid));
                });
            }
            Paper::Dots => {
                let side = px((1.6 * self.view.zoom).clamp(1.5, 3.));
                for y in marks(seen.top, seen.bottom) {
                    for x in marks(seen.left, seen.right) {
                        window.paint_quad(
                            fill(Bounds::new(self.dot([x, y]) - point(side / 2., side / 2.), size(side, side)), c.line).corner_radii(side / 2.),
                        );
                    }
                }
            }
            Paper::Plain | Paper::Other => {}
        });
    }

    pub(super) fn paint_head(&self, c: &Colors, window: &mut Window, cx: &mut App) {
        let z = self.view.zoom;
        if let Some(laid) = self.sheets.get("title") {
            let marks = self.marks_for("title", c);
            laid.sheet.paint(self.dot([0., TITLE]), self.area, &marks, c, &mut Screen { window, cx }, &mut |_, _, _| {});
        }
        let created = self.page.layout.created.to_zoned(vibenote_core::zone());
        let day = vibenote_core::templates::long_day(&created);
        let at = self.dot([0., DATE]);
        write(&day, 12.5 * z, c.low, at, px(18. * z), window, cx);
        let wide = if self.is_doc() { self.column() } else { 300. };
        let line = Bounds::new(self.dot([0., DATE + 26.]), size(px(wide * z), px(1.)));
        window.paint_quad(fill(line, c.line));
    }

    pub(super) fn paint_thing(&mut self, item: &Item, c: &Colors, window: &mut Window, cx: &mut App) {
        let area = self.screen(&self.frame_of(item));
        let z = self.view.zoom;
        let path = self.book.read(cx).index.asset(&self.vault, &self.page, &item.src);
        if item.kind == Kind::File {
            window.paint_quad(fill(area, c.bg).corner_radii(px(10. * z)));
            window.paint_quad(outline(area, c.line, gpui::BorderStyle::Solid).corner_radii(px(10. * z)));
            let (color, label, sort) = badge(&item.src);
            let mark = Bounds::new(area.origin + point(px(10. * z), (area.size.height - px(36. * z)) / 2.), size(px(36. * z), px(36. * z)));
            window.paint_quad(fill(mark, color).corner_radii(px(7. * z)));
            let shift = px((18. - label.chars().count() as f32 * 3.5) * z);
            write(&label, 10.5 * z, gpui::white().into(), mark.origin + point(shift, px(8. * z)), px(20. * z), window, cx);
            let name = item.src.rsplit('/').next().unwrap_or_default();
            let at = point(mark.right() + px(10. * z), area.center().y - px(19. * z));
            window.with_content_mask(Some(gpui::ContentMask { bounds: area }), |window| {
                write(name, 13.5 * z, c.text, at, px(20. * z), window, cx);
                let about = if path.is_file() { format!("{sort} · {}", size_of(&path)) } else { t("Not found").into() };
                write(&about, 12. * z, c.low, at + point(px(0.), px(19. * z)), px(18. * z), window, cx);
            });
            return;
        }
        let page = item.page.unwrap_or(1).max(1) - 1;
        match self.pictures.page(&path, page, area.size.width, window) {
            Some((image, _)) => {
                let _ = window.paint_image(area, area, Corners::all(px(4. * z)), image, 0, false);
            }
            None => {
                window.paint_quad(fill(area, c.bg).corner_radii(px(8. * z)));
                if self.pictures.is_broken(&path) {
                    let text = tf("Not readable: {}", &[&item.src]);
                    write(&text, 13. * z, c.low, area.origin + point(px(14. * z), px(12. * z)), px(20. * z), window, cx);
                }
            }
        }
        if item.kind == Kind::Pdf {
            window.paint_quad(outline(area, c.line, gpui::BorderStyle::Solid));
        }
    }

    pub(super) fn paint_text(&self, item: &Item, c: &Colors, window: &mut Window, cx: &mut App) {
        let Some(laid) = self.sheets.get(&item.id) else { return };
        let z = self.view.zoom;
        let editing = self.edit.as_ref().is_some_and(|edit| Self::sheet_key(&edit.place) == item.id);
        let over = matches!(&self.over, Over::Text(id) | Over::Math(id) | Over::Grip(id) | Over::Edge(id) if *id == item.id) && self.drag.is_none();
        if self.show.is_none() && (editing || over) && self.tool == super::Tool::Point {
            let frame = self.frame_of(item);
            let area = self.screen(&Frame { left: frame.left - 10., top: frame.top - 18., right: frame.right + 12., bottom: frame.bottom + 8. });
            let round = px(8. * z);
            window.paint_quad(outline(area, if editing { c.track } else { c.line }, gpui::BorderStyle::Solid).corner_radii(round));
            let bar = Bounds::new(area.origin + point(px(1.), px(1.)), size(area.size.width - px(2.), px(11. * z)));
            window.paint_quad(fill(bar, c.hover).corner_radii(Corners { top_left: round, top_right: round, ..Corners::default() }));
            let (side, middle) = (px(3. * z), bar.center());
            for shift in [-7., 0., 7.] {
                let at = middle + point(px(shift * z) - side / 2., -side / 2.);
                window.paint_quad(fill(Bounds::new(at, size(side, side)), c.low).corner_radii(side / 2.));
            }
        }
        let marks = self.marks_for(&item.id, c);
        let tones = self.tones(&item.id, cx);
        let mut charts = self.charts.borrow_mut();
        let mouse = matches!(&self.over, Over::Hot(id, Act::Chart(..) | Act::Sound(_)) if *id == item.id && self.inside && self.drag.is_none())
            .then_some(self.mouse);
        laid.sheet.paint(self.dot([item.x, item.y]), self.area, &marks, c, &mut Screen { window, cx }, &mut |alive, area, to| {
            let mouse = mouse.filter(|mouse| area.contains(mouse));
            let figure = match alive {
                Alive::Chart(figure) => figure,
                Alive::Sound(name) => {
                    let Some(tone) = tones.get(name) else { return };
                    return Card { name, state: tone.state, marks: &tone.marks, mouse, scale: z }.paint(area, c, to);
                }
            };
            let live = charts.entry((item.id.clone(), figure.nth)).or_default();
            live.stage = self.show.is_some();
            figure.paint(area, live, mouse, z, c, to);
        });
        self.paint_slips(item, laid, c, window);
    }

    fn marks_for(&self, key: &str, c: &Colors) -> Vec<(Bounds<Pixels>, gpui::Hsla)> {
        let mut out = self.found_marks(key, c);
        let Some(edit) = self.edit.as_ref().filter(|edit| Self::sheet_key(&edit.place) == key) else { return out };
        let Some(laid) = self.sheets.get(key) else { return out };
        let range = edit.buffer.range();
        if !range.is_empty() {
            out.extend(laid.sheet.rects(range).into_iter().map(|area| (area, c.pick.into())));
        }
        if let Some(marked) = edit.marked.clone().filter(|marked| !marked.is_empty()) {
            let under = |area: Bounds<Pixels>| Bounds::new(point(area.left(), area.bottom() - px(2.)), size(area.size.width, px(1.5)));
            out.extend(laid.sheet.rects(marked).into_iter().map(|area| (under(area), c.main.into())));
        }
        out
    }

    fn paint_drag(&self, c: &Colors, window: &mut Window) {
        match &self.drag {
            Some(Drag::Draw(draw)) => self.paint_stroke(&draw.stroke, c, window),
            Some(Drag::Marquee { from, to, .. }) => {
                let area = self.screen(&Frame::between(*from, *to));
                window.paint_quad(fill(area, c.soft).corner_radii(px(3.)));
                window.paint_quad(outline(area, c.main, gpui::BorderStyle::Solid).corner_radii(px(3.)));
            }
            Some(Drag::Lasso(spots)) => self.paint_line(spots, c.main.into(), window),
            Some(Drag::Change(change)) => change.strokes.iter().for_each(|stroke| self.paint_stroke(stroke, c, window)),
            _ => {}
        }
    }

    fn paint_mark(&self, c: &Colors, window: &mut Window, cx: &App) {
        let rubs = self.tool == Tool::Rub || matches!(self.drag, Some(Drag::Rub { .. }));
        if !(self.inside && self.has_mark() || matches!(self.drag, Some(Drag::Rub { .. }))) {
            return;
        }
        let round = |side: f32| Bounds::centered_at(self.mouse, size(px(side), px(side)));
        if rubs {
            let side = self.rub_reach() * 2. * self.view.zoom;
            window.paint_quad(fill(round(side), c.panel.opacity(0.4)).corner_radii(px(side / 2.)));
            return window.paint_quad(outline(round(side), c.mid, gpui::BorderStyle::Solid).corner_radii(px(side / 2.)));
        }
        let saved = &self.book.read(cx).saved;
        let Some(quill) = saved.quills.get(saved.quill) else { return };
        let side = (quill.width * self.view.zoom).max(5.);
        let color = super::strokes::color_of(&quill.color, c);
        let color = if quill.nib == vibenote_core::model::Nib::Marker { color.opacity(0.45) } else { color.opacity(1.) };
        window.paint_quad(fill(round(side + 2.), c.panel).corner_radii(px(side / 2. + 1.)));
        window.paint_quad(fill(round(side), color).corner_radii(px(side / 2.)));
    }

    fn paint_caret(&self, c: &Colors, window: &mut Window) {
        let whole = self.edit.as_ref().is_some_and(|edit| edit.buffer.range().is_empty());
        if !self.lit || self.maker.is_some() || !whole || !self.focus.is_focused(window) {
            return;
        }
        let Some(caret) = self.caret().filter(|_| self.charter.is_none()) else { return };
        let shrink = caret.size.height * 0.1;
        let area = Bounds::new(caret.origin + point(px(-1.), shrink), size(px(2.), caret.size.height - shrink * 2.));
        window.paint_quad(fill(area, c.main).corner_radii(px(1.)));
    }
}

fn write(text: &str, letters: f32, color: gpui::Rgba, at: Point<Pixels>, high: Pixels, window: &mut Window, cx: &mut App) {
    let run = TextRun { len: text.len(), font: face(false), color: color.into(), background_color: None, underline: None, strikethrough: None };
    let system = window.text_system().clone();
    let line = system.shape_line(SharedString::from(text.to_string()), px(letters), &[run], None);
    let _ = line.paint(at, high, TextAlign::Left, None, window, cx);
}
