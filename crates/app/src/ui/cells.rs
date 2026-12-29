use super::context::list;
use super::menu::{Act, Entry, Menu};
use super::window::Main;
use crate::board::Board;
use crate::sheet::FILLS;
use crate::strips::{DIAGRAM, FORMAT, SPREAD};
use gpui::{Context, Entity, Pixels, Point};
use std::rc::Rc;
use vibenote_core::calc::{Value, comma};
use vibenote_core::sheet::{format, places, with_places};
use vibenote_lang::{t, tf};

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Format,
    Fill,
    Align,
}

const FORMATS: &[(&str, f64)] =
    &[("#,##0", 1234.), ("#,##0.00", 1234.5), ("#,##0.00 €", 1234.5), ("$#,##0.00", 1234.5), ("0 %", 0.12), ("0.0 %", 0.125)];

impl Main {
    pub(super) fn table_menu(&self, at: Point<Pixels>, board: &Entity<Board>, mut ids: Vec<&'static str>, cx: &Context<Self>) -> Menu {
        let advanced = board.read(cx).here().is_some_and(|(table, _)| table.grid.look.is_some());
        ids.extend(["|", "table.row.above", "table.row.below", "table.column.left", "table.column.right", "|"]);
        ids.extend(["table.sort.up", "table.sort.down", "table.total"]);
        if advanced {
            ids.push("table.fill");
        }
        ids.push("table.chart");
        let mut entries = list(&ids, cx);
        entries.push(Entry::Split);
        let parts =
            [("percent", t("Number format"), Part::Format), ("palette", t("Cell color"), Part::Fill), ("align-c", t("Alignment"), Part::Align)];
        for (icon, title, part) in parts.into_iter().filter(|(.., part)| advanced || *part == Part::Align) {
            let board = board.clone();
            entries.push(Entry::keyed(icon, title, "›", move |main, _, cx| {
                let whole = part == Part::Format || board.read(cx).here().is_some_and(|here| here.1.row == 0);
                main.menu = Some(main.part_menu(at, &board, part, whole, cx));
            }));
        }
        let turn = if advanced { "table.simple" } else { "table.advance" };
        entries.extend(list(&["|", turn, "|", "table.row.delete", "table.column.delete", "table.delete"], cx));
        Menu::new(at, entries)
    }

    pub(super) fn style_menu(&self, at: Point<Pixels>, board: &Entity<Board>, id: &str, cx: &Context<Self>) -> Menu {
        if id == SPREAD {
            let inside = board.read(cx).edit.as_ref().is_some_and(|edit| edit.buffer.columns().is_some());
            let ids = ["columns.two", "columns.three", "columns.four", "|", "columns.off"];
            return Menu::new(at, list(&ids[..if inside { 5 } else { 3 }], cx));
        }
        if id == DIAGRAM {
            let ids: Vec<&'static str> = vibenote_core::diagram::KINDS.iter().map(|kind| kind.0).collect();
            return Menu::new(at, list(&ids, cx));
        }
        let part = if id == FORMAT { Part::Format } else { Part::Fill };
        let whole = part == Part::Format || board.read(cx).here().is_some_and(|here| here.1.row == 0);
        self.part_menu(at, board, part, whole, cx)
    }

    fn part_menu(&self, at: Point<Pixels>, board: &Entity<Board>, part: Part, whole: bool, cx: &Context<Self>) -> Menu {
        if part == Part::Align {
            return Menu::new(at, list(&["table.align.left", "table.align.center", "table.align.right"], cx));
        }
        let Some((table, spot)) = board.read(cx).here() else { return Menu::new(at, Vec::new()) };
        let style = table.grid.style(spot);
        let own = board.clone();
        let mut entries = vec![
            Entry::Check {
                icon: "columns",
                title: tf("Whole column {}", &[&vibenote_core::calc::column_name(spot.column)]),
                on: whole,
                act: Rc::new(move |main, _, cx| main.menu = Some(main.part_menu(at, &own, part, !whole, cx))),
            },
            Entry::Split,
        ];
        let own = board.clone();
        let act = move |value: String| -> Act {
            let board = own.clone();
            Rc::new(move |main, _, cx| {
                main.menu = None;
                board.update(cx, |board, cx| {
                    board.on_table(cx, |grid, spot| {
                        if part == Part::Format {
                            grid.set_format(spot, whole, &value)
                        } else {
                            grid.set_fill(spot, whole, &value)
                        }
                        spot
                    })
                });
            })
        };
        if part == Part::Fill {
            let now = style.fill.unwrap_or_default();
            let dots = FILLS.iter().map(|(name, color)| (gpui::rgb(*color).into(), now == *name, act(name.to_string()))).collect();
            entries.push(Entry::Dots(dots));
            entries.push(Entry::Check { icon: "x", title: t("No color").into(), on: now.is_empty(), act: act(String::new()) });
            return Menu::new(at, entries);
        }
        let mut add = |icon: &'static str, title: String, on: bool, value: String| entries.push(Entry::Check { icon, title, on, act: act(value) });
        let now = style.format.unwrap_or_default();
        add("text", t("Automatic").into(), now.is_empty(), String::new());
        for (code, sample) in FORMATS {
            add("numbers", format(Some(code), &Value::Number(*sample), comma()), now == *code, code.to_string());
        }
        let base = if now.is_empty() { "0" } else { &now };
        add("plus", t("More decimals").into(), false, with_places(base, places(base) + 1));
        add("minus", t("Fewer decimals").into(), false, with_places(base, places(base).saturating_sub(1)));
        Menu::new(at, entries)
    }
}
