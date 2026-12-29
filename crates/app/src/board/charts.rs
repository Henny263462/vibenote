use super::{Board, Place};
use gpui::{Context, Entity, MouseDownEvent, Subscription};
use gpui_component::input::InputState;
use vibenote_core::chart::{Data, Found, Plan, charts};
use vibenote_core::sheet::{Grid, Table};
use vibenote_lang::t;

pub struct Charter {
    pub id: String,
    pub nth: usize,
    pub title: Option<(Entity<InputState>, Subscription)>,
}

pub struct Open {
    pub plan: Plan,
    pub found: Found,
    pub grid: Option<Grid>,
    pub tables: Vec<String>,
}

fn name_of(table: &Table, index: usize) -> String {
    let own = table.grid.look.as_ref().and_then(|look| look.name.clone());
    own.unwrap_or_else(|| format!("{} {}", t("Table"), index + 1))
}

impl Board {
    fn text_of(&self, id: &str) -> Option<&str> {
        self.page.text(self.page.item(id)?).map(|text| &**text)
    }

    pub(super) fn open_chart(&self) -> Option<Open> {
        let charter = self.charter.as_ref()?;
        let text = self.text_of(&charter.id)?;
        let found = charts(text).into_iter().nth(charter.nth)?;
        let plan = Plan::read(&text[found.inner.clone()]);
        let grid = Data::grid(&plan, text, found.whole.start);
        let tables = Table::all(text).iter().enumerate().map(|(index, table)| name_of(table, index)).collect();
        Some(Open { plan, found, grid, tables })
    }

    pub(super) fn edit_chart(&mut self, id: &str, nth: usize, cx: &mut Context<Self>) {
        let at = self.text_of(id).and_then(|text| charts(text).into_iter().nth(nth)).map(|found| found.whole.start);
        let Some(at) = at else { return };
        self.start(Place::Item(id.into()), at, cx);
        self.charter = Some(Charter { id: id.into(), nth, title: None });
        cx.notify();
    }

    pub(super) fn alter_chart(&mut self, typing: bool, cx: &mut Context<Self>, change: impl FnOnce(&mut Plan)) {
        let Some(mut open) = self.open_chart() else { return };
        change(&mut open.plan);
        self.alter(typing, cx, |buffer| {
            let new = open.found.put(&buffer.text, &open.plan);
            buffer.replace(open.found.inner.clone(), &new);
            buffer.go(open.found.whole.start, false);
        });
        self.reveal = false;
    }

    pub(super) fn chart_table(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.charter.as_ref().map(|charter| charter.id.clone()) else { return };
        let Some(mut table) = self.text_of(&id).and_then(|text| Table::all(text).into_iter().nth(index)) else { return };
        let name = name_of(&table, index);
        let look = table.grid.look.get_or_insert_default();
        if look.name.is_none() {
            look.name = Some(name.clone());
            self.alter(false, cx, |buffer| buffer.replace(table.range.clone(), &table.grid.write()));
        }
        self.alter_chart(false, cx, |plan| {
            (plan.table, plan.x) = (name, String::new());
            plan.y.clear();
        });
    }

    pub(super) fn on_chart_button(&self, id: &str, nth: usize) -> bool {
        let charts = self.charts.borrow();
        let Some(live) = charts.get(&(id.to_string(), nth)) else { return false };
        live.gear.contains(&self.mouse) || live.legend.iter().any(|entry| entry.0.contains(&self.mouse))
    }

    pub(super) fn act_chart(&mut self, id: &str, nth: usize, at: usize, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let (gear, part) = {
            let charts = self.charts.borrow();
            let live = charts.get(&(id.to_string(), nth));
            let part = live.and_then(|live| live.legend.iter().find(|entry| entry.0.contains(&event.position)).map(|entry| entry.1));
            (live.is_some_and(|live| live.gear.contains(&event.position)), part)
        };
        if let Some(part) = part {
            if let Some(live) = self.charts.borrow_mut().get_mut(&(id.to_string(), nth)) {
                live.toggle(part);
            }
            return cx.notify();
        }
        if gear || event.click_count >= 2 {
            return self.edit_chart(id, nth, cx);
        }
        self.finish(cx);
        self.picked.clear();
        self.charted = Some((id.into(), at));
        cx.notify();
    }

    pub(super) fn run_chart(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let charted = self.charted.take();
        match (id, charted) {
            ("insert.chart" | "table.chart", _) => self.insert_chart(cx),
            ("chart.edit", Some((id, at))) => {
                let nth = self.text_of(&id).and_then(|text| charts(text).iter().position(|chart| chart.whole.start == at));
                if let Some(nth) = nth {
                    self.edit_chart(&id, nth, cx);
                }
            }
            ("chart.text", Some((id, at))) => {
                self.start(Place::Item(id), at, cx);
                self.alter(false, cx, |buffer| buffer.go(buffer.line(at).end + 1, false));
            }
            ("chart.delete", Some((id, at))) => {
                let found = self.text_of(&id).and_then(|text| charts(text).into_iter().find(|chart| chart.whole.start == at));
                if let Some(found) = found {
                    self.start(Place::Item(id), at, cx);
                    self.alter(false, cx, |buffer| buffer.replace(found.whole, ""));
                }
            }
            _ => return id.starts_with("chart."),
        }
        true
    }

    fn insert_chart(&mut self, cx: &mut Context<Self>) {
        if self.edit.as_ref().is_none_or(|edit| edit.place == Place::Title) {
            self.begin_text(cx);
        }
        let near = self.here().map(|(table, _)| table.range.end);
        let any = self.edit.as_ref().is_some_and(|edit| !Table::all(&edit.buffer.text[..edit.buffer.head]).is_empty());
        let mut start = 0;
        self.alter(false, cx, |buffer| {
            let chart = "```chart\ntype: columns\n```";
            if let Some(end) = near {
                let back = if buffer.text[end..].starts_with("\n\n") { "" } else { "\n" };
                buffer.replace(end..end, &format!("\n\n{chart}{back}"));
                start = end + 2;
                return;
            }
            let sample = format!("| {} | {} |\n| --- | --- |\n| A | 12 |\n| B | 19 |\n| C | 7 |\n<!-- sheet {{}} -->\n\n", t("Name"), t("Value"));
            let text = if any { chart.to_string() } else { sample + chart };
            buffer.put_block(&text, 0);
            let head = buffer.head;
            start = charts(&buffer.text).iter().map(|chart| chart.whole.start).find(|at| *at + 1 >= head).unwrap_or(0);
        });
        let Some(Place::Item(id)) = self.edit.as_ref().map(|edit| edit.place.clone()) else { return };
        let nth = self.text_of(&id).and_then(|text| charts(text).iter().position(|chart| chart.whole.start == start));
        if let Some(nth) = nth {
            self.edit_chart(&id, nth, cx);
            self.reveal = true;
        }
    }
}
