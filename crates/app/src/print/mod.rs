mod cuts;
mod fonts;
mod leaf;
mod paper;
mod photo;
mod spool;
mod words;

use crate::canvas::label;
use crate::theme::Colors;
use gpui::{Bounds, Pixels, point, px, size};
use krilla::Document;
use krilla::action::{Action, LinkAction};
use krilla::annotation::{Annotation, LinkAnnotation, Target};
use krilla::destination::XyzDestination;
use krilla::geom::{Point, Rect, Transform};
use krilla::metadata::Metadata;
use krilla::outline::{Outline, OutlineNode};
use krilla::page::PageSettings;
use leaf::{Goal, Leaf};
use paper::{Paper, Store, spot};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use vibenote_core::page::Page;

pub use leaf::Tools;
pub use spool::{owner, print};

const EDGE: f32 = 45.;
const FOOT: f32 = 24.;
const POINT: f32 = 0.75;
const BROAD: f32 = 900.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Size {
    #[default]
    A4,
    A5,
    A3,
    Letter,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Turn {
    #[default]
    Auto,
    Tall,
    Wide,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub size: Size,
    pub turn: Turn,
    pub lines: bool,
    pub deep: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self { size: Size::A4, turn: Turn::Auto, lines: true, deep: false }
    }
}

impl Setup {
    fn sheet(&self, broad: bool) -> (f32, f32) {
        let (wide, high) = match self.size {
            Size::A4 => (595.28, 841.89),
            Size::A5 => (419.53, 595.28),
            Size::A3 => (841.89, 1190.55),
            Size::Letter => (612., 792.),
        };
        let lying = self.turn == Turn::Wide || self.turn == Turn::Auto && broad;
        if lying { (high, wide) } else { (wide, high) }
    }
}

struct Plan {
    leaf: Leaf,
    sheet: (f32, f32),
    scale: f32,
    tops: Vec<f32>,
    first: usize,
}

impl Plan {
    fn new(leaf: Leaf, setup: &Setup, first: usize) -> Self {
        let frame = leaf.frame;
        let sheet = setup.sheet(frame.wide() > BROAD);
        let scale = POINT * ((sheet.0 - EDGE * 2.) / (frame.wide() * POINT)).min(1.);
        let high = (sheet.1 - EDGE * 2.) / scale;
        let mut tops = vec![frame.top];
        tops.extend(cuts::cuts(&leaf.blocks, &leaf.ink, frame.top, frame.bottom, high));
        Self { leaf, sheet, scale, tops, first }
    }

    fn view(&self, index: usize) -> Bounds<Pixels> {
        let (top, most) = (self.tops[index], (self.sheet.1 - EDGE * 2.) / self.scale);
        let high = self.tops.get(index + 1).map_or(most, |next| next - top);
        Bounds::new(point(px(self.leaf.frame.left), px(top)), size(px((self.sheet.0 - EDGE * 2.) / self.scale), px(high)))
    }

    fn place(&self, y: f32) -> XyzDestination {
        let index = self.tops.iter().rposition(|top| *top <= y + 0.5).unwrap_or(0);
        XyzDestination::new(self.first + index, Point::from_xy(EDGE, EDGE + (y - self.tops[index]) * self.scale - 6.))
    }

    fn node(&self) -> OutlineNode {
        let mut stack: Vec<(u8, OutlineNode)> = vec![(0, OutlineNode::new(self.leaf.name().into(), self.place(self.leaf.frame.top)))];
        let close = |stack: &mut Vec<(u8, OutlineNode)>| {
            let (_, node) = stack.pop().unwrap_or_else(|| unreachable!());
            stack.last_mut().into_iter().for_each(|(_, last)| last.push_child(node.clone()));
        };
        for (level, name, y) in &self.leaf.heads {
            while stack.len() > 1 && stack.last().is_some_and(|(last, _)| last >= level) {
                close(&mut stack);
            }
            stack.push((*level, OutlineNode::new(name.clone(), self.place(*y))));
        }
        while stack.len() > 1 {
            close(&mut stack);
        }
        stack.remove(0).1
    }
}

pub struct Made {
    pub data: Arc<Vec<u8>>,
    pub count: usize,
}

pub fn make(pages: Vec<Page>, setup: &Setup, mut tools: Tools) -> Result<Made, String> {
    let mut plans: Vec<Plan> = Vec::new();
    let mut count = 0;
    for page in pages {
        let plan = Plan::new(Leaf::new(page, &mut tools), setup, count);
        count += plan.tops.len();
        plans.push(plan);
    }
    let mut store = Store { leaves: true, ..Store::default() };
    let first = build(&plans, count, setup, &mut tools, &mut store);
    let data = first.or_else(|_| {
        store.leaves = false;
        build(&plans, count, setup, &mut tools, &mut store)
    });
    Ok(Made { data: Arc::new(data?), count })
}

fn build(plans: &[Plan], count: usize, setup: &Setup, tools: &mut Tools, store: &mut Store) -> Result<Vec<u8>, String> {
    let c = Colors { bg: tools.colors.panel, ..tools.colors };
    let mut document = Document::new();
    let mut outline = Outline::new();
    for plan in plans {
        let settings = PageSettings::from_wh(plan.sheet.0, plan.sheet.1).ok_or("size")?;
        let links = plan.leaf.links();
        for index in 0..plan.tops.len() {
            let view = plan.view(index);
            let mut page = document.start_page_with(settings.clone());
            let mut surface = page.surface();
            let shift = [EDGE - view.left().as_f32() * plan.scale, EDGE - view.top().as_f32() * plan.scale];
            surface.push_transform(&Transform::from_row(plan.scale, 0., 0., plan.scale, shift[0], shift[1]));
            let mut paper = Paper { surface: &mut surface, window: tools.window, pictures: tools.pictures, store };
            paper.clip(view);
            plan.leaf.draw(view, setup.lines, &c, &mut paper);
            paper.surface.pop();
            paper.surface.pop();
            if count > 1 {
                let text = format!("{} / {count}", plan.first + index + 1);
                let words = label(paper.window, &text, px(8.5), 400., c.low.into());
                let at = point(px(plan.sheet.0 / 2.) - words.width() / 2., px(plan.sheet.1 - FOOT - 6.));
                crate::canvas::Canvas::words(&mut paper, &words, at, px(12.));
            }
            surface.finish();
            for (area, goal) in links.iter().filter(|(area, _)| view.contains(&area.center())) {
                let put = |at: gpui::Point<Pixels>| spot(point(at.x * plan.scale + px(shift[0]), at.y * plan.scale + px(shift[1])));
                let (from, to) = (put(area.origin), put(area.bottom_right()));
                let Some(rect) = Rect::from_ltrb(from.x, from.y, to.x, to.y) else { continue };
                let target = match goal {
                    Goal::Web(url) => Target::Action(Action::Link(LinkAction::new(url.clone()))),
                    Goal::Spot(y) => Target::Destination(plan.place(*y).into()),
                };
                page.add_annotation(Annotation::new_link(LinkAnnotation::new(rect, target), None));
            }
            page.finish();
        }
        outline.push_child(plan.node());
    }
    document.set_outline(outline);
    let title = plans.first().map_or(String::new(), |plan| plan.leaf.name().to_string());
    document.set_metadata(Metadata::new().title(title).creator("VibeNote".into()).language(vibenote_lang::code().into()));
    document.finish().map_err(|error| format!("{error:?}"))
}
