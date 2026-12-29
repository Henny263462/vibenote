use crate::board::{Job, Kit, compose};
use crate::book::book;
use crate::canvas::Screen;
use crate::chart::Live;
use crate::pictures::Pictures;
use crate::sheet::{Shapes, Sheet};
use crate::theme::colors;
use gpui::{App, Context, Entity, Window, canvas, prelude::*, px};
use std::rc::Rc;
use vibenote_core::page::Page;

#[derive(Default)]
pub struct Passage {
    pictures: Pictures,
    shapes: Shapes,
    page: Option<Page>,
}

pub type Reach<V> = fn(&mut V) -> &mut Passage;

impl Passage {
    fn sheet(&mut self, path: &str, text: &str, wide: f32, letters: f32, window: &mut Window, cx: &App) -> Option<Sheet> {
        let shelf = book(cx).read(cx);
        let vault = shelf.vault.clone()?;
        if self.page.as_ref().is_none_or(|page| page.path != path) {
            self.page = Page::load(&vault, path).ok();
        }
        let job = Job { key: String::new(), text: text.into(), wide, cursor: None, title: false };
        let index = shelf.index.clone();
        self.shapes.turn();
        let kit = Kit {
            page: self.page.as_ref()?,
            vault: &vault,
            index: &index,
            colors: colors(cx),
            zoom: 1.,
            letters: letters * shelf.print.size.unwrap_or(shelf.saved.letters),
            font: &shelf.print.font.clone().unwrap_or_default(),
            names: shelf.names,
            turned: &Default::default(),
            stage: true,
            shapes: &mut self.shapes,
            pictures: &mut self.pictures,
            window,
        };
        Some(compose(&job, kit))
    }

    pub fn draw<V: 'static>(
        &mut self,
        (path, text): (&str, &str),
        (wide, letters): (f32, f32),
        reach: Reach<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> impl IntoElement + use<V> {
        let sheet = Rc::new(self.sheet(path, text, wide, letters, window, cx));
        let entity: Entity<V> = cx.entity();
        let get = move |cx: &mut App, work: &mut dyn FnMut(&mut Pictures)| entity.update(cx, |view, _| work(&mut reach(view).pictures));
        self.pictures.fetch(cx.entity_id(), get, cx);
        let high = sheet.as_ref().as_ref().map_or(px(0.), |sheet| sheet.size.height);
        let paint = move |area: gpui::Bounds<gpui::Pixels>, _: (), window: &mut Window, cx: &mut App| {
            let c = colors(cx);
            let Some(sheet) = sheet.as_ref() else { return };
            let view = area.intersect(&window.content_mask().bounds);
            sheet.paint(area.origin, view, &[], &c, &mut Screen { window, cx }, &mut |figure, area, to| {
                let mut live = Live::default();
                live.stage = true;
                figure.paint(area, &mut live, None, 1., &c, to);
            });
        };
        canvas(|_, _, _| (), paint).flex_none().w(px(wide)).h(high)
    }
}
