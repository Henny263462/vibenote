use super::paper::Paper;
use crate::board::{Job, Kit, compose, shade};
use crate::canvas::{Canvas, Words, label};
use crate::chart::Live;
use crate::pictures::Pictures;
use crate::sheet::{Act, Deco, Shapes, Sheet};
use crate::theme::Colors;
use gpui::{Bounds, Pixels, Point, RenderImage, Window, point, px, size};
use krilla::geom::PathBuilder;
use std::sync::Arc;
use vibenote_core::index::Index;
use vibenote_core::ink::{Frame, Spot, frame, outlines};
use vibenote_core::markdown::{Block, Target, lines, plain};
use vibenote_core::model::{Item, Kind, Nib, Paper as Pattern};
use vibenote_core::page::{DOC_WIDTH, Page};
use vibenote_core::vault::Vault;

const HEAD: f32 = 26.;
const LARGE: f32 = 420.;

pub struct Tools<'a> {
    pub vault: &'a Vault,
    pub index: &'a Index,
    pub colors: Colors,
    pub letters: f32,
    pub font: String,
    pub pictures: &'a mut Pictures,
    pub shapes: &'a mut Shapes,
    pub window: &'a mut Window,
}

enum Thing {
    Picture(Bounds<Pixels>, Arc<RenderImage>),
    Sheet(Point<Pixels>, Sheet),
}

pub struct Leaf {
    page: Page,
    things: Vec<Thing>,
    texts: usize,
    title: Sheet,
    day: Words,
    pub frame: Frame,
    pub blocks: Vec<(f32, f32)>,
    pub ink: Vec<(f32, f32)>,
    pub heads: Vec<(u8, String, f32)>,
}

pub enum Goal {
    Web(String),
    Spot(f32),
}

impl Leaf {
    pub fn new(page: Page, tools: &mut Tools) -> Self {
        let mut items: Vec<Item> = page.layout.items.iter().filter(|item| item.kind != Kind::Ink).cloned().collect();
        items.sort_by_key(|item| (item.kind == Kind::Text, item.z));
        let texts = items.partition_point(|item| item.kind != Kind::Text);
        let (mut things, mut heads) = (Vec::new(), Vec::new());
        for item in &items {
            let at = point(px(item.x), px(item.y));
            if matches!(item.kind, Kind::Image | Kind::Pdf) {
                let (wide, leaf) = (item.w.unwrap_or(400.), item.page.unwrap_or(1).max(1) - 1);
                let file = tools.index.asset(tools.vault, &page, &item.src);
                let Some((image, natural)) = tools.pictures.page(&file, leaf, px(wide), tools.window) else { continue };
                let high = item.h.unwrap_or(wide * natural.height.as_f32() / natural.width.as_f32().max(1.));
                things.push(Thing::Picture(Bounds::new(at, size(px(wide), px(high))), image));
                continue;
            }
            let text = if item.kind == Kind::File { Some(format!("[[{}]]", item.src).into()) } else { page.text(item).cloned() };
            let Some(text) = text else { continue };
            let sheet = arrange(&page, text.clone(), page.limit(item), false, tools);
            heads.extend(headings(&text, &sheet).into_iter().map(|(level, name, y)| (level, name, y + item.y)));
            things.push(Thing::Sheet(at, sheet));
        }
        heads.sort_by(|a, b| a.2.total_cmp(&b.2));
        let texts = texts.min(things.len());
        let parts = things.iter().map(Thing::frame).chain(page.strokes.iter().map(|stroke| frame(stroke)));
        let content = parts.fold(Frame::new(0., 0., 1., 1.), Frame::join);
        let title = arrange(&page, page.layout.title.as_str().into(), content.right.clamp(480., DOC_WIDTH), true, tools);
        let created = page.layout.created.to_zoned(vibenote_core::zone());
        let day = label(tools.window, &vibenote_core::templates::long_day(&created), px(12.5), 400., tools.colors.low.into());
        let top = -HEAD - 20. - title.size.height.as_f32();
        let head = Frame::new(0., top, title.reach().as_f32().max(day.width().as_f32()), 1.);
        let mut leaf = Self { frame: content.join(head), blocks: vec![(top, 1.)], ink: Vec::new(), page, things, texts, title, day, heads };
        leaf.find_blocks();
        leaf
    }

    fn find_blocks(&mut self) {
        for thing in &self.things {
            let whole = thing.frame();
            match thing {
                Thing::Picture(..) => self.blocks.push((whole.top, whole.bottom)),
                Thing::Sheet(at, sheet) => self.blocks.extend(sheet_blocks(sheet, at.y.as_f32())),
            }
        }
        for (_, _, y) in &self.heads {
            self.blocks.push((*y, *y + 64.));
        }
        let strokes = self.page.strokes.iter().map(|stroke| frame(stroke));
        self.ink = strokes.filter(|frame| frame.high() < LARGE).map(|frame| (frame.top, frame.bottom)).collect();
    }

    pub fn draw(&self, view: Bounds<Pixels>, lines: bool, c: &Colors, paper: &mut Paper) {
        if lines {
            self.pattern(view, c, paper);
        }
        let top = point(px(0.), px(self.frame.top.min(-HEAD - 20. - self.title.size.height.as_f32())));
        let top = point(top.x, px(-HEAD - 20.) - self.title.size.height).max(&top);
        self.title.paint(top, view, &[], c, paper, &mut |_, _, _| {});
        paper.words(&self.day, point(px(0.), px(-HEAD - 14.)), px(18.));
        paper.fill(crate::canvas::thin(point(px(0.), px(-14.)), px(self.frame.right.max(300.))), c.line.into(), Default::default());
        let (under, over) = self.things.split_at(self.texts);
        under.iter().for_each(|thing| thing.draw(view, c, paper));
        self.strokes(Nib::Marker, view, c, paper);
        over.iter().for_each(|thing| thing.draw(view, c, paper));
        self.strokes(Nib::Pen, view, c, paper);
    }

    fn pattern(&self, view: Bounds<Pixels>, c: &Colors, paper: &mut Paper) {
        let grid = self.page.layout.background == Pattern::Grid;
        if !grid && self.page.layout.background != Pattern::Lines {
            return;
        }
        let steps = |from: Pixels, to: Pixels| {
            let first = (from.as_f32() / 24.).ceil() as i32;
            (first..=(to.as_f32() / 24.).floor() as i32).map(|step| px(step as f32 * 24.))
        };
        for y in steps(view.top(), view.bottom()).filter(|y| grid || *y > px(0.)) {
            paper.line(&[point(view.left(), y), point(view.right(), y)], px(0.7), c.line.into());
        }
        for x in steps(view.left(), view.right()).filter(|_| grid) {
            paper.line(&[point(x, view.top()), point(x, view.bottom())], px(0.7), c.line.into());
        }
    }

    fn strokes(&self, nib: Nib, view: Bounds<Pixels>, c: &Colors, paper: &mut Paper) {
        let seen = Frame::new(view.left().as_f32(), view.top().as_f32(), view.size.width.as_f32(), view.size.height.as_f32());
        for stroke in self.page.strokes.iter().filter(|stroke| stroke.tool == nib && frame(stroke).meets(&seen)) {
            paper.fill_path(trace(&outlines(stroke)), shade(stroke, c));
        }
    }

    pub fn links(&self) -> Vec<(Bounds<Pixels>, Goal)> {
        let mut out = Vec::new();
        for thing in &self.things {
            let Thing::Sheet(at, sheet) = thing else { continue };
            for chunk in &sheet.chunks {
                let Some(text) = &chunk.text else { continue };
                for (range, target) in &text.targets {
                    let Target::Url(url) = target else { continue };
                    let bars = text.bars(range.clone(), px(0.)).into_iter();
                    out.extend(bars.map(|bar| (bar + chunk.area.origin + *at, Goal::Web(url.clone()))));
                }
            }
            for deco in &sheet.decos {
                let Deco::Hot { area, act: Act::Jump(offset) } = deco else { continue };
                let goal = sheet.chunks.iter().find(|chunk| chunk.src.start <= *offset && *offset <= chunk.src.end);
                out.extend(goal.map(|chunk| (*area + *at, Goal::Spot((chunk.area.top() + at.y).as_f32()))));
            }
        }
        out
    }

    pub fn name(&self) -> &str {
        &self.page.layout.title
    }
}

impl Thing {
    fn frame(&self) -> Frame {
        match self {
            Self::Picture(area, _) => Frame::new(area.left().as_f32(), area.top().as_f32(), area.size.width.as_f32(), area.size.height.as_f32()),
            Self::Sheet(at, sheet) => Frame::new(at.x.as_f32(), at.y.as_f32(), sheet.reach().as_f32(), sheet.size.height.as_f32()),
        }
    }

    fn draw(&self, view: Bounds<Pixels>, c: &Colors, paper: &mut Paper) {
        match self {
            Self::Picture(area, image) if area.intersects(&view) => paper.image(*area, image, px(0.)),
            Self::Picture(..) => {}
            Self::Sheet(at, sheet) => sheet.paint(*at, view, &[], c, paper, &mut |figure, area, to| {
                let mut live = Live::default();
                live.stage = true;
                figure.paint(area, &mut live, None, 1., c, to);
            }),
        }
    }
}

fn arrange(page: &Page, text: Arc<str>, wide: f32, title: bool, tools: &mut Tools) -> Sheet {
    let job = Job { key: String::new(), text, wide, cursor: None, title };
    let kit = Kit {
        page,
        vault: tools.vault,
        index: tools.index,
        colors: tools.colors,
        zoom: 1.,
        letters: tools.letters,
        font: &tools.font,
        names: 0,
        turned: &Default::default(),
        stage: true,
        shapes: tools.shapes,
        pictures: tools.pictures,
        window: tools.window,
    };
    compose(&job, kit)
}

fn headings(text: &str, sheet: &Sheet) -> Vec<(u8, String, f32)> {
    let found = lines(text).into_iter().filter_map(|line| {
        let Block::Heading(level) = line.block else { return None };
        let chunk = sheet.chunks.iter().find(|chunk| chunk.src.start != usize::MAX && line.range.contains(&chunk.src.start))?;
        Some((level, plain(&text[line.content..line.range.end]).trim().to_string(), chunk.area.top().as_f32()))
    });
    found.filter(|(_, name, _)| !name.is_empty()).collect()
}

fn sheet_blocks(sheet: &Sheet, top: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for chunk in &sheet.chunks {
        let from = top + chunk.area.top().as_f32();
        match &chunk.text {
            Some(text) => {
                let high = text.high.as_f32();
                out.extend((0..=text.line.wrap_boundaries().len()).map(|row| (from + row as f32 * high, from + (row + 1) as f32 * high)));
            }
            None => continue,
        }
    }
    let whole = |deco: &&Deco| match deco {
        Deco::Fill { area, .. } | Deco::Frame { area, .. } => area.size.width > px(2.) && area.size.height < px(LARGE / 2.),
        Deco::Hot { .. } => false,
        _ => true,
    };
    let area = |deco: &Deco| (top + deco.area().top().as_f32(), top + deco.area().bottom().as_f32());
    out.extend(sheet.decos.iter().filter(whole).map(area));
    out
}

fn trace(parts: &[Vec<Spot>]) -> PathBuilder {
    let mut path = PathBuilder::new();
    for spots in parts {
        let Some(mut last) = spots.first().copied() else { continue };
        path.move_to(last[0], last[1]);
        for spot in &spots[1..] {
            path.quad_to(last[0], last[1], (last[0] + spot[0]) / 2., (last[1] + spot[1]) / 2.);
            last = *spot;
        }
        path.line_to(last[0], last[1]);
        path.close();
    }
    path
}
