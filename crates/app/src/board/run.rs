use super::{Board, Said, Tool};
use gpui::{Context, Window, px};
use vibenote_core::markdown::Align;
use vibenote_core::model::{Paper, Shape};
use vibenote_core::text::Look;
use vibenote_lang::t;

impl Board {
    pub fn run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let writing = self.edit.is_some();
        match id {
            "edit.undo" => self.undo(true, cx),
            "edit.redo" => self.undo(false, cx),
            "edit.cut" => self.copy(true, cx),
            "edit.copy" => self.copy(false, cx),
            "edit.paste" => self.paste(false, cx),
            "edit.paste.plain" => self.paste(true, cx),
            "edit.all" if writing => self.alter(false, cx, |buffer| buffer.select_all()),
            "edit.all" if self.is_doc() => {
                self.begin_text(cx);
                self.alter(false, cx, |buffer| buffer.select_all());
            }
            "edit.all" => self.pick_all(cx),
            "edit.twin" => self.twin(cx),
            "edit.delete" if writing => self.alter(false, cx, |buffer| buffer.delete(false)),
            "edit.delete" => self.delete_picked(cx),
            "pick.front" => self.layer(true, cx),
            "pick.back" => self.layer(false, cx),
            "pick.lock" => self.lock(cx),
            "pick.unlock" => self.unlock_all(cx),
            "tool.point" => self.choose(Tool::Point, cx),
            "tool.pen" => self.choose(Tool::Pen, cx),
            "tool.rub" => self.choose(Tool::Rub, cx),
            "tool.lasso" => self.choose(Tool::Lasso, cx),
            "tool.hand" => self.choose(Tool::Hand, cx),
            "tool.finger" => self.book.update(cx, |book, cx| book.set(cx, |saved| saved.finger = !saved.finger)),
            "tool.line" => self.choose(Tool::Form(Shape::Line), cx),
            "tool.arrow" => self.choose(Tool::Form(Shape::Arrow), cx),
            "tool.rect" => self.choose(Tool::Form(Shape::Rect), cx),
            "tool.ellipse" => self.choose(Tool::Form(Shape::Ellipse), cx),
            "tool.triangle" => self.choose(Tool::Form(Shape::Triangle), cx),
            "view.in" => self.zoom_to(self.view.zoom * 1.15, self.area.center(), cx),
            "view.out" => self.zoom_to(self.view.zoom / 1.15, self.area.center(), cx),
            "view.reset" => self.zoom_to(1., self.area.center(), cx),
            "view.fit" => self.fit(cx),
            "text.find" => self.open_find(false, window, cx),
            "text.replace" => self.open_find(true, window, cx),
            "insert.file" => self.ask_files(cx),
            "insert.date" => self.alter_or_start(cx, |buffer| buffer.insert(&vibenote_core::day())),
            "insert.time" => self.alter_or_start(cx, |buffer| buffer.insert(&vibenote_core::clock())),
            "paper.plain" => self.paper(Paper::Plain, cx),
            "paper.dots" => self.paper(Paper::Dots, cx),
            "paper.grid" => self.paper(Paper::Grid, cx),
            "paper.lines" => self.paper(Paper::Lines, cx),
            _ => return self.run_text(id, cx) || self.run_table(id, cx),
        }
        true
    }

    fn paper(&mut self, paper: Paper, cx: &mut Context<Self>) {
        if self.is_doc() {
            return cx.emit(Said::Note(t("Paper is only available on free pages.").into()));
        }
        self.keep_past(false);
        self.page.layout.background = paper;
        self.touch(cx);
    }

    fn run_text(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let look = match id {
            "text.plain" => Look::Text,
            "text.h1" => Look::Heading(1),
            "text.h2" => Look::Heading(2),
            "text.h3" => Look::Heading(3),
            "text.h4" => Look::Heading(4),
            "text.list" => Look::Bullet,
            "text.numbers" => Look::Number,
            "text.task" => Look::Task,
            "text.quote" => Look::Quote,
            _ => return self.run_marks(id, cx),
        };
        self.alter_or_start(cx, |buffer| buffer.set_look(look));
        true
    }

    fn run_marks(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let block =
            |board: &mut Self, text: &str, cursor: usize, cx: &mut Context<Self>| board.alter_or_start(cx, |buffer| buffer.put_block(text, cursor));
        match id {
            "text.bold" => self.alter_or_start(cx, |buffer| buffer.toggle("**")),
            "text.italic" => self.alter_or_start(cx, |buffer| buffer.toggle("*")),
            "text.under" => self.alter_or_start(cx, |buffer| buffer.wrap("<u>", "</u>")),
            "text.strike" => self.alter_or_start(cx, |buffer| buffer.toggle("~~")),
            "text.marker" => self.alter_or_start(cx, |buffer| buffer.toggle("==")),
            "text.code" => self.alter_or_start(cx, |buffer| buffer.toggle("`")),
            "text.math" => self.alter_or_start(cx, |buffer| buffer.toggle("$")),
            "text.clear" => self.alter_or_start(cx, |buffer| buffer.clear_marks()),
            "text.link" => self.alter_or_start(cx, |buffer| {
                let text = buffer.selected().to_string();
                if text.is_empty() {
                    buffer.insert("[[");
                } else {
                    buffer.insert(&format!("[[{text}]]"));
                }
            }),
            "insert.table" => block(self, "|  |  |  |\n| --- | --- | --- |\n|  |  |  |\n|  |  |  |", 2, cx),
            "insert.code" => block(self, "```\n\n```", 4, cx),
            "insert.math" => block(self, "$$\n\n$$", 3, cx),
            "insert.line" => block(self, "---\n", 4, cx),
            "insert.callout" => block(self, "> [!info] ", 10, cx),
            "text.up" => self.alter(false, cx, |buffer| buffer.move_lines(false)),
            "text.down" => self.alter(false, cx, |buffer| buffer.move_lines(true)),
            _ => return false,
        }
        true
    }

    fn run_table(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(what) = id.strip_prefix("table.") else { return false };
        let what = what.to_string();
        self.alter(false, cx, |buffer| {
            buffer.table(|rows, aligns, row, column| {
                let wide = aligns.len();
                match what.as_str() {
                    "row.above" => rows.insert(row.max(1), vec![String::new(); wide]),
                    "row.below" => rows.insert(row + 1, vec![String::new(); wide]),
                    "row.delete" if rows.len() > 1 => drop(rows.remove(row)),
                    "column.left" | "column.right" => {
                        let at = if what.ends_with("left") { column } else { column + 1 };
                        rows.iter_mut().for_each(|row| row.insert(at, String::new()));
                        aligns.insert(at, Align::Left);
                    }
                    "column.delete" => {
                        rows.iter_mut().for_each(|row| drop(row.remove(column)));
                        aligns.remove(column);
                    }
                    "align.left" => aligns[column] = Align::Left,
                    "align.center" => aligns[column] = Align::Center,
                    "align.right" => aligns[column] = Align::Right,
                    "delete" => rows.clear(),
                    _ => {}
                }
            });
        });
        true
    }

    pub fn in_table(&self) -> bool {
        self.edit.as_ref().is_some_and(|edit| {
            let line = edit.buffer.line(edit.buffer.head);
            edit.buffer.text[line].trim_start().starts_with('|')
        })
    }

    pub fn low_caret(&self) -> Option<(gpui::Point<gpui::Pixels>, bool)> {
        let caret = self.caret()?;
        let under = caret.bottom() + px(330.) < self.area.bottom() || caret.top() - self.area.top() < px(330.);
        Some((if under { caret.bottom_left() + gpui::point(px(0.), px(6.)) } else { caret.origin - gpui::point(px(0.), px(6.)) }, under))
    }
}
