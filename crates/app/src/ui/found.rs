use super::Ask;
use super::menu::{Entry, Menu};
use super::side::Side;
use super::widgets::{heading, icon};
use super::window::Main;
use crate::book::book;
use crate::sheet::badge;
use crate::theme::Colors;
use gpui::{
    ClickEvent, Context, Div, FontWeight, HighlightStyle, Pixels, Point, SharedString, Stateful, StyledText, Task, Window, div, prelude::*, px,
};
use vibenote_core::search::{Found, Hit, Shown, search};
use vibenote_core::vault::{split, title};
use vibenote_lang::{many, t, tf};

const MOST: usize = 80;

const FILTERS: &[(&str, &str, &str)] = &[
    ("heading", "Only in the title", "title:"),
    ("line", "All words in one line", "line:\""),
    ("hash", "With a tag", "tag:"),
    ("folder", "In a section", "path:"),
    ("image", "With pictures", "has:image"),
    ("pdf", "With a PDF", "has:pdf"),
    ("clip", "With attachments", "has:file"),
    ("mic", "With recordings", "has:audio"),
    ("pen", "With drawings", "has:ink"),
    ("formula", "With formulas", "has:formula"),
    ("table", "With tables", "has:table"),
    ("task", "With open tasks", "is:open"),
    ("clock", "Changed in the last week", "changed:week"),
    ("calendar", "Created in the last month", "created:month"),
    ("minus", "Without a word", "-"),
    ("quote", "Exact words", "\""),
];

#[derive(Default)]
pub struct Seek {
    asked: Option<(u64, String)>,
    pub found: Option<Found>,
    work: Option<Task<()>>,
}

pub fn ask_of(hit: &Hit, line: Option<&Shown>, fresh: bool) -> Ask {
    match (&hit.home, line) {
        (Some(home), _) => Ask::Open(home.clone(), fresh),
        (None, _) if hit.file => Ask::File(hit.path.clone()),
        (None, Some(line)) => Ask::Spot(hit.path.clone(), line.src.clone(), line.offset, fresh),
        (None, None) => Ask::Open(hit.path.clone(), fresh),
    }
}

impl Side {
    pub(super) fn look(&mut self, query: String, cx: &mut Context<Self>) {
        if query.is_empty() {
            self.seek = Seek::default();
            return;
        }
        let shelf = book(cx).read(cx);
        let wish = (shelf.round, query);
        if self.seek.asked.as_ref() == Some(&wish) {
            return;
        }
        let (index, papers, text) = (shelf.index.clone(), shelf.papers.clone(), wish.1.clone());
        let work = cx.background_executor().spawn(async move { search(&index, &papers, &text, MOST) });
        self.seek.asked = Some(wish);
        self.seek.work = Some(cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |side, cx| {
                side.seek.found = Some(found);
                cx.notify();
            });
        }));
    }

    pub(super) fn first(&self) -> Option<Ask> {
        self.seek.found.as_ref()?.hits.first().map(|hit| ask_of(hit, hit.lines.first(), false))
    }

    pub(super) fn found(&self, found: &Found, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let count = match found.all {
            0 => t("Nothing found").to_string(),
            all if all > MOST => tf("The best {} of {}", &[&MOST, &all]),
            all => many(all, "1 result", "{} results"),
        };
        let near = found.near.iter().map(|(old, new)| tf("Nothing for “{}”, showing “{}”", &[old, new]));
        let near = near.map(|text| div().px(px(9.)).pb(px(6.)).text_size(px(12.)).line_height(px(17.)).text_color(c.mid).child(text));
        let rows: Vec<_> = found.hits.iter().enumerate().map(|(index, hit)| self.hit(index, hit, c, cx)).collect();
        let help = t("Try fewer words. The filter icon next to the search shows all filters.");
        div()
            .id("hits")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(div().px(px(9.)).pb(px(6.)).child(heading(count, c)))
            .children(near)
            .children(rows)
            .when(found.hits.is_empty(), |list| list.child(div().px(px(9.)).text_size(px(12.)).line_height(px(18.)).text_color(c.low).child(help)))
    }

    fn hit(&self, index: usize, hit: &Hit, c: &Colors, cx: &mut Context<Self>) -> Div {
        let hover = c.hover;
        let drawn = hit.home.as_deref().filter(|_| !hit.lines.is_empty() && hit.path.to_lowercase().ends_with(".svg"));
        let folder = split(drawn.unwrap_or(&hit.path)).0.replace('/', " / ");
        let name = drawn.map_or_else(|| hit.title.clone(), |home| title(home).to_string());
        let mark = if drawn.is_some() {
            div().size(px(17.)).flex_none().flex().items_center().justify_center().child(icon("pen", 14., c.low))
        } else if hit.file {
            let (color, label, _) = badge(&hit.title);
            let label = div().text_size(px(6.5)).font_weight(FontWeight::BOLD).text_color(gpui::white()).child(label);
            div().size(px(17.)).flex_none().flex().items_center().justify_center().rounded(px(4.)).bg(color).child(label)
        } else {
            div().size(px(17.)).flex_none().flex().items_center().justify_center().child(icon("page", 14., c.low))
        };
        let head = ask_of(hit, None, false);
        let glow = HighlightStyle { color: Some(c.accent.into()), font_weight: Some(FontWeight::SEMIBOLD), ..HighlightStyle::default() };
        let lines = hit.lines.iter().enumerate().map(|(at, line)| {
            let ask = ask_of(hit, Some(line), false);
            let marks: Vec<_> = line.marks.iter().map(|mark| (mark.clone(), glow)).collect();
            div()
                .id(("line", index * 8 + at))
                .ml(px(24.))
                .px(px(6.))
                .py(px(2.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(c.mid)
                .line_clamp(2)
                .hover(move |style| style.bg(hover))
                .child(StyledText::new(SharedString::from(line.text.clone())).with_highlights(marks))
                .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| cx.emit(ask.clone().fresh(event.modifiers().control))))
        });
        let lines: Vec<_> = lines.collect();
        let more = (hit.more > 0).then(|| many(hit.more, "1 more place", "{} more places"));
        div()
            .pb(px(5.))
            .child(
                div()
                    .id(("hit", index))
                    .h(px(27.))
                    .px(px(7.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .hover(move |style| style.bg(hover))
                    .child(mark)
                    .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(name))
                    .child(div().flex_1().min_w(px(20.)).truncate().text_size(px(11.)).text_color(c.low).child(folder))
                    .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| cx.emit(head.clone().fresh(event.modifiers().control)))),
            )
            .children(lines)
            .children(more.map(|more| div().ml(px(30.)).text_size(px(11.)).text_color(c.low).child(more)))
    }

    pub(super) fn add_filter(&mut self, filter: &str, window: &mut Window, cx: &mut Context<Self>) {
        let old = self.search.read(cx).value().trim().to_string();
        let gap = if old.is_empty() { "" } else { " " };
        let text = format!("{old}{gap}{filter}");
        self.seek(&text, window, cx);
    }
}

impl Main {
    pub(super) fn filter_menu(&self, at: Point<Pixels>) -> Menu {
        let entry = |(icon, title, filter): &(&'static str, &'static str, &'static str)| {
            let filter = t(filter);
            Entry::keyed(icon, t(title), filter, move |main, window, cx| main.side.update(cx, |side, cx| side.add_filter(filter, window, cx)))
        };
        Menu::new(at, FILTERS.iter().map(entry).collect())
    }
}
