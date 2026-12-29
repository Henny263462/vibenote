use super::Ask;
use crate::book::book;
use crate::theme::{Colors, FONT, colors};
use gpui::{
    App, Bounds, Context, EventEmitter, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Rgba, ScrollEvent,
    SharedString, TextAlign, TextRun, Window, canvas, div, fill, font, point, prelude::*, px, size,
};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use vibenote_core::index::Graph;
use vibenote_lang::tf;

const AHEAD: Duration = Duration::from_millis(220);
const NAMES: usize = 220;
const LONGEST: usize = 34;

type Pull = (Point<Pixels>, [f32; 2], Option<usize>, bool);

pub struct Net {
    graph: Graph,
    order: Vec<usize>,
    round: u64,
    at: [f32; 2],
    zoom: f32,
    area: Bounds<Pixels>,
    drag: Option<Pull>,
    over: Option<usize>,
    own: bool,
}

fn settle(graph: &mut Graph) {
    let start = Instant::now();
    while start.elapsed() < AHEAD && graph.step() {}
}

fn ranked(graph: &Graph) -> Vec<usize> {
    let mut order: Vec<usize> = (0..graph.dots.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(graph.dots[*index].links));
    order
}

impl EventEmitter<Ask> for Net {}

impl Net {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let shelf = book(cx);
        cx.observe(&shelf, |net, shelf, cx| {
            let (round, index) = (shelf.read(cx).names, shelf.read(cx).index.clone());
            if net.round != round {
                net.round = round;
                let first = net.graph.dots.is_empty();
                net.graph = Graph::new(&index, &net.graph);
                if first {
                    settle(&mut net.graph);
                }
                net.order = ranked(&net.graph);
            }
            cx.notify();
        })
        .detach();
        let mut graph = Graph::new(&shelf.read(cx).index, &Graph::default());
        settle(&mut graph);
        let order = ranked(&graph);
        Self { graph, order, round: shelf.read(cx).names, at: [0., 0.], zoom: 1., area: Bounds::default(), drag: None, over: None, own: false }
    }

    fn fit(&mut self) {
        let frame = vibenote_core::ink::bounds(self.graph.dots.iter().map(|dot| dot.at)).grow(60.);
        if !self.graph.dots.is_empty() {
            let (wide, high) = (self.area.size.width.as_f32(), self.area.size.height.as_f32());
            self.zoom = (wide / frame.wide()).min(high / frame.high()).clamp(0.04, 1.6);
            self.at = frame.middle();
        }
    }

    fn place(&self, at: [f32; 2]) -> Point<Pixels> {
        self.area.center() + point(px((at[0] - self.at[0]) * self.zoom), px((at[1] - self.at[1]) * self.zoom))
    }

    fn spot(&self, at: Point<Pixels>) -> [f32; 2] {
        let by = at - self.area.center();
        [by.x.as_f32() / self.zoom + self.at[0], by.y.as_f32() / self.zoom + self.at[1]]
    }

    fn hit(&self, at: Point<Pixels>) -> Option<usize> {
        let spot = self.spot(at);
        (0..self.graph.dots.len()).find(|index| vibenote_core::ink::far(self.graph.dots[*index].at, spot) < self.graph.reach(*index) + 5. / self.zoom)
    }

    fn down(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let hit = self.hit(event.position);
        let start = hit.map_or(self.at, |index| self.graph.dots[index].at);
        self.drag = Some((event.position, start, hit, false));
        cx.notify();
    }

    fn moved(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((from, start, hit, far)) = &mut self.drag else {
            let over = self.hit(event.position);
            if over != self.over {
                self.over = over;
                cx.notify();
            }
            return;
        };
        let by = event.position - *from;
        *far |= by.x.abs() > px(4.) || by.y.abs() > px(4.);
        let by = [by.x.as_f32() / self.zoom, by.y.as_f32() / self.zoom];
        match hit {
            Some(index) => {
                self.graph.dots[*index].at = [start[0] + by[0], start[1] + by[1]];
                self.graph.heat = self.graph.heat.max(0.25);
            }
            None => {
                self.at = [start[0] - by[0], start[1] - by[1]];
                self.own = true;
            }
        }
        cx.notify();
    }

    fn up(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, _, Some(index), false)) = self.drag.take() {
            cx.emit(Ask::Open(self.graph.dots[index].path.clone(), !event.modifiers.alt));
        }
        cx.notify();
    }

    fn wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keep = self.spot(event.position);
        self.own = true;
        self.zoom = (self.zoom * (event.delta.pixel_delta(px(56.)).y.as_f32() * 0.0022).exp()).clamp(0.03, 5.);
        let now = self.spot(event.position);
        self.at = [self.at[0] + keep[0] - now[0], self.at[1] + keep[1] - now[1]];
        cx.notify();
    }

    fn paint(&mut self, area: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> bool {
        self.area = area;
        let moving = self.graph.step();
        if !self.own && self.drag.is_none() {
            self.fit();
        }
        let c = colors(cx);
        let mut close: HashSet<usize> = self.over.into_iter().collect();
        for (from, to) in &self.graph.edges {
            match self.over {
                Some(over) if over == *from => {
                    close.insert(*to);
                }
                Some(over) if over == *to => {
                    close.insert(*from);
                }
                _ => {}
            }
        }
        let calm = c.track.opacity((900. / self.graph.edges.len().max(1) as f32).clamp(0.18, 1.));
        self.paint_edges(false, calm, window);
        let shown = area.dilate(px(60.));
        window.paint_layer(|window| {
            for index in (0..self.graph.dots.len()).filter(|index| !close.contains(index)) {
                self.paint_dot(index, if self.over.is_some() { c.track } else { self.tint(index, &c) }, &shown, window);
            }
        });
        if self.over.is_some() {
            self.paint_edges(true, c.main, window);
        }
        window.paint_layer(|window| {
            for index in &close {
                self.paint_dot(*index, if self.over == Some(*index) { c.main } else { self.tint(*index, &c) }, &shown, window);
            }
        });
        window.paint_layer(|window| {
            for (index, at) in self.names(&close, &shown) {
                let color = if self.over == Some(index) { c.text } else { c.mid };
                self.paint_name(index, at, color, window, cx);
            }
        });
        moving || self.graph.heat > 0.02
    }
}

impl Net {
    fn names(&self, close: &HashSet<usize>, shown: &Bounds<Pixels>) -> Vec<(usize, Point<Pixels>)> {
        let big = self.order.iter().take(NAMES).map(|index| self.dot(*index)).filter(|(_, side)| *side > px(11.));
        let mut taken: Vec<Bounds<Pixels>> = big.map(|(at, side)| Bounds::centered_at(at, size(side, side))).collect();
        let mut out = Vec::new();
        let least = if self.zoom > 0.6 { 0 } else { (0.9 / self.zoom) as usize };
        let known = |index: &usize| self.over.is_none() && self.graph.dots[*index].links >= least || close.contains(index);
        let wanted = self.order.iter().copied().filter(known);
        for index in self.over.into_iter().chain(wanted.filter(|index| Some(*index) != self.over)) {
            let (at, side) = self.dot(index);
            if !shown.contains(&at) {
                continue;
            }
            let top = at + point(px(0.), side / 2. + px(3.));
            let wide = px(self.graph.dots[index].title.chars().count().min(LONGEST) as f32 * 6.4 + 10.);
            let area = Bounds::new(top - point(wide / 2., px(1.)), size(wide, px(18.)));
            if taken.iter().any(|other| other.intersects(&area)) {
                continue;
            }
            taken.push(area);
            out.push((index, top));
            if out.len() == NAMES {
                break;
            }
        }
        out
    }

    fn dot(&self, index: usize) -> (Point<Pixels>, Pixels) {
        let least = (300. / self.graph.dots.len().max(1) as f32).clamp(0.2, 0.5);
        (self.place(self.graph.dots[index].at), px(self.graph.reach(index) * 2. * self.zoom.clamp(least, 1.6)))
    }

    fn tint(&self, index: usize, c: &Colors) -> Rgba {
        if self.graph.dots[index].links == 0 { c.low } else { c.mid }
    }

    fn paint_dot(&self, index: usize, color: Rgba, shown: &Bounds<Pixels>, window: &mut Window) {
        let (at, side) = self.dot(index);
        if shown.contains(&at) {
            window.paint_quad(fill(Bounds::centered_at(at, size(side, side)), color).corner_radii(side / 2.));
        }
    }

    fn paint_edges(&self, lit: bool, color: Rgba, window: &mut Window) {
        let mut builder = PathBuilder::stroke(px(if lit { 1.6 } else { 1. }));
        let mut any = false;
        for (from, to) in &self.graph.edges {
            if self.over.is_some_and(|over| over == *from || over == *to) == lit {
                let (from, to) = (self.place(self.graph.dots[*from].at), self.place(self.graph.dots[*to].at));
                if Bounds::from_corners(from.min(&to), from.max(&to)).intersects(&self.area) {
                    builder.move_to(from);
                    builder.line_to(to);
                    any = true;
                }
            }
        }
        if let Some(path) = builder.build().ok().filter(|_| any) {
            window.paint_path(path, color);
        }
    }

    fn paint_name(&self, index: usize, at: Point<Pixels>, color: Rgba, window: &mut Window, cx: &mut App) {
        let title = &self.graph.dots[index].title;
        let title: String = if title.chars().count() > LONGEST { title.chars().take(LONGEST - 1).chain(['…']).collect() } else { title.clone() };
        let run = TextRun { len: title.len(), font: font(FONT), color: color.into(), background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(SharedString::from(title), px(11.5), &[run], None);
        let _ = line.paint(at - point(line.width() / 2., px(0.)), px(16.), TextAlign::Left, None, window, cx);
    }
}

impl Render for Net {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let entity = cx.entity();
        let count = tf("{} pages, {} links", &[&self.graph.dots.len(), &self.graph.edges.len()]);
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .cursor(if self.over.is_some() { gpui::CursorStyle::PointingHand } else { gpui::CursorStyle::Arrow })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_move(cx.listener(Self::moved))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|net, _, _, _| net.drag = None))
            .on_scroll(cx.listener(Self::wheel))
            .child(
                canvas(
                    |_, _, _| {},
                    move |area, (), window, cx| {
                        if entity.update(cx, |net, cx| net.paint(area, window, cx)) {
                            window.request_animation_frame();
                        }
                    },
                )
                .size_full(),
            )
            .child(div().absolute().left(px(18.)).bottom(px(16.)).text_size(px(12.)).text_color(c.low).child(count))
    }
}
