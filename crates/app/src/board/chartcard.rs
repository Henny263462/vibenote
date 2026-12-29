use super::Board;
use super::charts::Open;
use crate::chart::{PALETTES, icon_of};
use crate::pointer::shield;
use crate::sheet::Deco;
use crate::theme::Colors;
use crate::ui::widgets::{card, icon, tip, tool_button};
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, SharedString, Stateful, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use vibenote_core::chart::{Data, KINDS, Kind, Plan, Trait};
use vibenote_lang::t;

const WIDE: f32 = 560.;
const HIGHS: &[(&str, Option<f32>)] = &[("S", Some(220.)), ("M", None), ("L", Some(440.))];

type Change = Box<dyn Fn(&mut Plan)>;

fn traits(kind: Kind) -> Vec<(Trait, &'static str, bool)> {
    let values = (Trait::Labels, t("Values"), false);
    let legend = (Trait::Plain, t("Legend"), true);
    let grid = (Trait::Bare, t("Grid lines"), true);
    match kind {
        Kind::Columns | Kind::Bars => vec![(Trait::Stacked, t("Stacked"), false), (Trait::Sharp, t("Rounded"), true), values, legend, grid],
        Kind::Line => vec![(Trait::Smooth, t("Smooth"), false), (Trait::Points, t("Points"), false), values, legend, grid],
        Kind::Area => {
            vec![
                (Trait::Stacked, t("Stacked"), false),
                (Trait::Smooth, t("Smooth"), false),
                (Trait::Points, t("Points"), false),
                values,
                legend,
                grid,
            ]
        }
        Kind::Pie | Kind::Donut => vec![(Trait::Labels, t("Values instead of percent"), false), legend],
        Kind::Scatter => vec![legend, grid],
        Kind::Radar => vec![(Trait::Points, t("Points"), false), legend],
    }
}

impl Board {
    fn plan_button(&self, button: Stateful<Div>, change: Change, cx: &mut Context<Self>) -> Stateful<Div> {
        button.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |board, _, _, cx| {
                cx.stop_propagation();
                board.alter_chart(false, cx, |plan| change(plan));
            }),
        )
    }

    fn title_field(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<Input> {
        let charter = self.charter.as_mut()?;
        if charter.title.is_none() {
            let state = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(t("Title"));
                state.set_value(SharedString::from(title.to_string()), window, cx);
                state
            });
            let hear = cx.subscribe_in(&state, window, |board, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let title = state.read(cx).value().trim().to_string();
                    board.alter_chart(true, cx, |plan| plan.title = title);
                }
                InputEvent::PressEnter { .. } => {
                    board.charter = None;
                    window.focus(&board.focus.clone(), cx);
                }
                _ => {}
            });
            charter.title = Some((state, hear));
        }
        charter.title.as_ref().map(|(state, _)| Input::new(state).appearance(false).bordered(false).focus_bordered(false).h(px(28.)))
    }

    pub(super) fn chart_card(&mut self, c: &Colors, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let open = self.open_chart()?;
        let (id, nth) = self.charter.as_ref().map(|charter| (charter.id.clone(), charter.nth))?;
        let item = self.page.item(&id)?;
        let origin = self.dot([item.x, item.y]) - self.area.origin;
        let sheet = self.sheets.get(&id)?.sheet.clone();
        let area = sheet.decos.iter().find_map(|deco| match deco {
            Deco::Chart { area, figure } if figure.nth == nth => Some(*area + origin),
            _ => None,
        })?;
        let title = self.title_field(&open.plan.title, window, cx)?;
        let rows = self.chart_rows(&open, title, c, cx);
        let body = card(c)
            .relative()
            .occlude()
            .child(shield())
            .w(px(WIDE))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(9.))
            .text_size(px(12.5))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(rows);
        let high = self.area.size.height;
        let left = area.left().min(self.area.size.width - px(WIDE + 16.)).max(px(8.));
        let place = div().absolute().left(left);
        Some(if area.bottom() + px(255.) < high {
            place.top(area.bottom() + px(8.)).child(body)
        } else if area.top() > px(255.) {
            place.bottom(high - area.top() + px(8.)).child(body)
        } else {
            place.bottom(px(10.)).child(body)
        })
    }

    fn chart_rows(&mut self, open: &Open, title: Input, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let plan = &open.plan;
        let kinds: Vec<_> = KINDS
            .iter()
            .map(|(kind, key, name, _)| {
                let button = tool_button(*key, icon_of(*kind), plan.kind == *kind, c).tooltip(tip(t(name), ""));
                self.plan_button(button, Box::new(|plan| plan.kind = *kind), cx)
            })
            .collect();
        let palettes: Vec<_> = PALETTES
            .iter()
            .map(|palette| {
                let on = plan.palette == palette.key;
                let dots = (0..4).map(|index| div().w(px(7.)).h(px(16.)).bg(palette.color(index, c.dark)));
                let button = div()
                    .id(palette.name)
                    .p(px(4.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(if on { c.main } else { c.panel })
                    .cursor_pointer()
                    .tooltip(tip(t(palette.name), ""))
                    .child(div().flex().rounded(px(4.)).overflow_hidden().children(dots));
                self.plan_button(button, Box::new(|plan| plan.palette = palette.key.into()), cx)
            })
            .collect();
        let close = tool_button("chart-done", "x", false, c).on_mouse_down(
            MouseButton::Left,
            cx.listener(|board, _, window, cx| {
                cx.stop_propagation();
                board.charter = None;
                window.focus(&board.focus.clone(), cx);
                cx.notify();
            }),
        );
        let first = line().gap(px(2.)).children(kinds).child(div().flex_1()).children(palettes).child(close);
        let mut chips: Vec<Stateful<Div>> = Vec::new();
        for (one, name, turned) in traits(plan.kind) {
            chips.push(self.plan_button(chip(name, name.into(), plan.has(one) != turned, c), Box::new(move |plan| plan.flip(one)), cx));
        }
        let highs: Vec<_> = HIGHS
            .iter()
            .map(|(name, high)| {
                let on = plan.height == *high || *name == "M" && !HIGHS.iter().any(|one| one.1 == plan.height);
                self.plan_button(chip(*name, (*name).into(), on, c), Box::new(|plan| plan.height = *high), cx)
            })
            .collect();
        let field = div().flex_1().rounded(px(8.)).border_1().border_color(c.line).px(px(3.)).child(title);
        let mut out = vec![
            first.into_any_element(),
            line().child(field).child(label(t("Height"), c)).children(highs).into_any_element(),
            line().flex_wrap().children(chips).into_any_element(),
        ];
        if let Some(grid) = &open.grid {
            out.extend(self.chart_axes(plan, &Data::heads(grid), &Data::new(plan, grid), c, cx));
        }
        if plan.data.is_empty() && open.tables.len() > 1 {
            let tables = open.tables.iter().enumerate().map(|(index, name)| {
                chip(("table", index), name.clone(), plan.table.to_lowercase() == name.to_lowercase(), c).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |board, _, _, cx| {
                        cx.stop_propagation();
                        board.chart_table(index, cx);
                    }),
                )
            });
            out.push(line().flex_wrap().child(label(t("Table"), c)).children(tables.collect::<Vec<_>>()).into_any_element());
        }
        out
    }

    fn chart_axes(&mut self, plan: &Plan, heads: &[String], data: &Data, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let x = heads.iter().position(|head| same(head, &plan.x)).unwrap_or(0);
        let now: Vec<String> = if plan.y.is_empty() { data.series.iter().map(|one| one.name.clone()).collect() } else { plan.y.clone() };
        let single = plan.kind.is_round();
        let (mut across, mut up) = (Vec::new(), Vec::new());
        for (index, head) in heads.iter().enumerate().filter(|(_, head)| !head.is_empty()) {
            let (name, own, mut list) = (head.clone(), head.clone(), now.clone());
            across.push(self.plan_button(chip(("x", index), name.clone(), index == x, c), Box::new(move |plan| plan.x = own.clone()), cx));
            if index == x {
                continue;
            }
            let on = if single { now.first().is_some_and(|first| same(first, head)) } else { now.iter().any(|one| same(one, head)) };
            if single {
                list = vec![name.clone()];
            } else if on {
                list.retain(|one| !same(one, head));
            } else {
                list.push(name.clone());
                list.sort_by_key(|one| heads.iter().position(|head| same(head, one)));
            }
            up.push(self.plan_button(chip(("y", index), name, on, c), Box::new(move |plan| plan.y = list.clone()), cx));
        }
        let round = plan.kind.is_round() || plan.kind == Kind::Radar;
        vec![
            line().flex_wrap().child(label(if round { t("Labels") } else { t("X axis") }, c)).children(across).into_any_element(),
            line().flex_wrap().child(label(if round { t("Numbers") } else { t("Y axis") }, c)).children(up).into_any_element(),
        ]
    }
}

fn line() -> Div {
    div().flex().items_center().gap(px(5.))
}

fn label(text: &'static str, c: &Colors) -> Div {
    div().min_w(px(66.)).text_color(c.low).child(text)
}

fn chip(id: impl Into<gpui::ElementId>, name: String, on: bool, c: &Colors) -> Stateful<Div> {
    let hover = if on { c.soft } else { c.hover };
    div()
        .id(id)
        .h(px(26.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(5.))
        .max_w(px(180.))
        .rounded(px(7.))
        .border_1()
        .border_color(if on { c.accent_line } else { c.line })
        .when(on, |chip| chip.bg(c.soft).font_weight(FontWeight::MEDIUM))
        .text_color(if on { c.text } else { c.mid })
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .when(on, |chip| chip.child(icon("check", 12., c.accent)))
        .child(div().truncate().child(name))
}
