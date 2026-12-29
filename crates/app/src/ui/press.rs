use super::Ask;
use super::widgets::{card, choice, choices, icon, main_button, quiet_button, small_icon};
use crate::book::book;
use crate::pdf::Book;
use crate::pictures::{Pictures, to_render};
use crate::print::{Made, Setup, Size, Tools, Turn, make, owner, print};
use crate::theme::{Colors, colors};
use futures::channel::oneshot;
use gpui::{Context, Div, EventEmitter, FontWeight, RenderImage, Stateful, Task, Window, div, img, prelude::*, px};
use std::path::PathBuf;
use std::sync::Arc;
use vibenote_core::page::Page;
use vibenote_lang::{t, tf};

const WIDE: f32 = 420.;
const HIGH: f32 = 540.;

pub struct Press {
    path: String,
    open: Option<Page>,
    made: Option<Result<Made, String>>,
    at: usize,
    shown: Option<Arc<RenderImage>>,
    work: Task<()>,
    busy: bool,
}

impl EventEmitter<Ask> for Press {}

impl Press {
    pub fn new(path: String, open: Option<Page>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut press = Self { path, open, made: None, at: 0, shown: None, work: Task::ready(()), busy: false };
        press.renew(window, cx);
        press
    }

    fn renew(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.made = None;
        self.work = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(30)).await;
            let _ = this.update_in(cx, |press, window, cx| {
                press.made = press.build(window, cx);
                let count = press.made.as_ref().and_then(|made| made.as_ref().ok()).map_or(0, |made| made.count);
                press.at = press.at.min(count.saturating_sub(1));
                press.look(cx);
            });
        });
        cx.notify();
    }

    fn paths(&self, cx: &Context<Self>) -> (Vec<String>, bool) {
        let book = book(cx).read(cx);
        let below: Vec<String> =
            book.tree.find(&self.path).map(|node| node.pages()).unwrap_or_default().iter().map(|page| page.path.clone()).collect();
        if self.open.is_none() || book.saved.print.deep { (below, self.open.is_some()) } else { (vec![self.path.clone()], below.len() > 1) }
    }

    fn build(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Result<Made, String>> {
        let paths = self.paths(cx).0;
        let shelf = book(cx).read(cx);
        let vault = shelf.vault.clone()?;
        let load = |path: &String| match &self.open {
            Some(page) if page.path == *path => Some(page.clone()),
            _ => Page::load(&vault, path).ok(),
        };
        let pages: Vec<Page> = paths.iter().filter_map(load).collect();
        let tools = Tools {
            vault: &vault,
            index: &shelf.index.clone(),
            colors: Colors::paper(&shelf.saved.accent),
            letters: shelf.print.size.unwrap_or(shelf.saved.letters),
            font: shelf.print.font.clone().unwrap_or_default(),
            pictures: &mut Pictures::sharp(),
            shapes: &mut Default::default(),
            window,
        };
        Some(make(pages, &shelf.saved.print, tools))
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(Ok(made)) = &self.made else { return };
        let (data, at) = (made.data.clone(), self.at);
        let job = cx.background_executor().spawn(async move {
            let book = Book::new(data.to_vec())?;
            let (wide, high) = *book.sizes.get(at)?;
            Some(to_render(book.image(at, 2. * (WIDE / wide).min(HIGH / high))?))
        });
        self.work = cx.spawn(async move |this, cx| {
            let image = job.await;
            let _ = this.update(cx, |press, cx| {
                press.shown = image;
                cx.notify();
            });
        });
    }

    fn turn(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(Ok(made)) = &self.made else { return };
        self.at = self.at.saturating_add_signed(by).min(made.count - 1);
        self.look(cx);
    }

    pub fn save(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(Ok(made)) = &self.made else { return };
        cx.emit(match vibenote_core::files::write(&path, &made.data) {
            Ok(()) => Ask::Say(tf("Exported to {}", &[&path.display()]), false),
            Err(error) => Ask::Say(tf("Export failed: {}", &[&format!("{error:#}")]), true),
        });
    }

    fn name(&self, cx: &Context<Self>) -> String {
        let own = self.open.as_ref().map(|page| page.layout.title.clone());
        own.or_else(|| book(cx).read(cx).tree.find(&self.path).map(|node| node.name.clone())).unwrap_or_default()
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        let start = dirs::document_dir().unwrap_or_default();
        let asked = cx.prompt_for_new_path(&start, Some(&format!("{}.pdf", self.name(cx))));
        self.work = cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = asked.await else { return };
            let path = if path.extension().is_some() { path } else { path.with_extension("pdf") };
            let _ = this.update(cx, |press, cx| press.save(path, cx));
        });
    }

    fn print(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(made)) = &self.made else { return };
        let (data, name, setup, owner) = (made.data.clone(), self.name(cx), book(cx).read(cx).saved.print, owner(window));
        let (send, done) = oneshot::channel();
        std::thread::spawn(move || send.send(print(owner, &data, &name, &setup)));
        self.busy = true;
        self.work = cx.spawn(async move |this, cx| {
            let done = done.await;
            let _ = this.update(cx, |press, cx| {
                press.busy = false;
                match done {
                    Ok(Ok(true)) => cx.emit(Ask::Say(t("Sent to the printer").into(), false)),
                    Ok(Err(error)) => cx.emit(Ask::Say(tf("Printing failed: {}", &[&error]), true)),
                    _ => cx.notify(),
                }
            });
        });
        cx.notify();
    }

    fn pick(&self, button: Stateful<Div>, cx: &mut Context<Self>, change: impl Fn(&mut Setup) + 'static) -> Stateful<Div> {
        button.on_click(cx.listener(move |press, _, window, cx| {
            book(cx).update(cx, |book, cx| book.set(cx, |saved| change(&mut saved.print)));
            press.renew(window, cx);
        }))
    }

    fn options(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let setup = book(cx).read(cx).saved.print;
        let sizes = [("A4", Size::A4), ("A5", Size::A5), ("A3", Size::A3), ("Letter", Size::Letter)]
            .map(|(label, size)| self.pick(choice(label, setup.size == size, c), cx, move |setup| setup.size = size));
        let turns = [(t("Automatic"), Turn::Auto), (t("Portrait"), Turn::Tall), (t("Landscape"), Turn::Wide)]
            .map(|(label, turn)| self.pick(choice(label, setup.turn == turn, c), cx, move |setup| setup.turn = turn));
        let lines = [(t("With"), true), (t("Without"), false)]
            .map(|(label, lines)| self.pick(choice(label, setup.lines == lines, c), cx, move |setup| setup.lines = lines));
        let deep = [(t("Only this page"), false), (t("With subpages"), true)]
            .map(|(label, deep)| self.pick(choice(label, setup.deep == deep, c), cx, move |setup| setup.deep = deep));
        let part = |name: &'static str, row: Div| {
            div().flex().flex_col().items_start().gap(px(6.)).child(div().text_size(px(12.5)).text_color(c.mid).child(name)).child(row)
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(17.))
            .child(part(t("Paper"), choices(c).children(sizes)))
            .child(part(t("Orientation"), choices(c).children(turns)))
            .child(part(t("Squares and lines of the paper"), choices(c).children(lines)))
            .when(self.paths(cx).1, |list| list.child(part(t("Pages"), choices(c).children(deep))))
    }

    fn preview(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let count = self.made.as_ref().and_then(|made| made.as_ref().ok()).map_or(0, |made| made.count);
        let quiet = |text: String| div().text_size(px(13.)).text_color(c.low).child(text);
        let sheet = match (&self.made, &self.shown) {
            (Some(Err(why)), _) => quiet(tf("Export failed: {}", &[why])),
            (_, Some(image)) => {
                let size = image.size(0).map(|side| side.0 as f32 / 2.);
                div().w(px(size.width)).h(px(size.height)).bg(gpui::white()).shadow_md().child(img(image.clone()).size_full())
            }
            _ => quiet(t("Preparing the preview …").into()),
        };
        let pager = div()
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .text_size(px(12.5))
            .text_color(c.mid)
            .child(small_icon("before", "left", c).on_click(cx.listener(|press, _, _, cx| press.turn(-1, cx))))
            .child(tf("{} of {}", &[&(self.at + 1), &count]))
            .child(small_icon("after", "right", c).on_click(cx.listener(|press, _, _, cx| press.turn(1, cx))));
        div()
            .w(px(WIDE + 40.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().h(px(HIGH + 32.)).rounded(px(10.)).bg(c.hover).flex().items_center().justify_center().child(sheet))
            .child(if count > 1 { pager } else { div().h(px(30.)) })
    }
}

impl Render for Press {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let ready = matches!(self.made, Some(Ok(_))) && !self.busy;
        let save = quiet_button("save", t("Save as PDF"), &c).when(ready, |button| button.on_click(cx.listener(|press, _, _, cx| press.choose(cx))));
        let print = main_button("print", if self.busy { t("Printing …") } else { t("Print …") }, &c)
            .when(ready, |button| button.on_click(cx.listener(|press, _, window, cx| press.print(window, cx))));
        let close = small_icon("close", "x", &c).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close)));
        let head = div()
            .pb(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(icon("print", 17., c.accent))
            .child(div().flex_1().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).truncate().child(self.name(cx)))
            .child(close);
        let side = div()
            .w(px(310.))
            .flex()
            .flex_col()
            .child(self.options(&c, cx))
            .child(div().pb(px(38.)).flex().justify_end().gap(px(9.)).child(save).child(print));
        card(&c).p(px(20.)).child(head).child(div().flex().gap(px(24.)).child(self.preview(&c, cx)).child(side))
    }
}
