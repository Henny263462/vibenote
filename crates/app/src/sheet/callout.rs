use super::lay::Lay;
use super::shape::{Cast, Mode};
use super::{Act, Deco};
use gpui::{Bounds, Hsla, Pixels, point, px, size};
use vibenote_core::markdown::{Block, Line, lines};
use vibenote_lang::t;

impl Lay<'_, '_> {
    pub(super) fn callout(&mut self, rows: &[Line]) {
        let c = self.desk.colors;
        let kind = rows[0].callout.clone().unwrap_or_default();
        let shut = if let Block::Callout { shut, .. } = rows[0].block { shut } else { None };
        let calm = kind == "section";
        let (color, name, title) = kind_of(&kind, &c);
        let (pad, start) = (self.desk.px(if calm { 0. } else { 14. }), self.y + self.desk.px(4.));
        self.y = start + self.desk.px(if calm { 2. } else { 10. });
        let side = self.desk.px(17.);
        let left = pad + side + self.desk.px(8.);
        let mark = Bounds::new(point(pad, self.y + self.desk.px(3.5)), size(side, side));
        let within = rows.get(1).zip(rows.last()).is_some_and(|(first, last)| self.active(&(first.range.start..last.range.end)));
        let closed = shut == Some(true) && !within;
        let chevron = if closed { "right" } else { "down" };
        if calm {
            self.decos.push(Deco::Icon { area: mark, name: chevron, color: c.mid.into() });
        } else {
            self.decos.push(Deco::Icon { area: mark, name, color });
        }
        if shut.is_some() && !calm {
            let area = Bounds::new(point(self.width - pad - side, mark.top()), size(side, side));
            self.decos.push(Deco::Icon { area, name: chevron, color });
            self.fold_spot(area, rows[0].range.start);
        }
        if shut.is_some() || calm {
            self.fold_spot(mark, rows[0].range.start);
        }
        let head = Cast { weight: 650., ..Cast::plain(color) };
        self.width -= pad;
        if rows[0].content == rows[0].range.end && !self.active(&rows[0].range) {
            let line = self.desk.label(title, head);
            self.decos.push(Deco::Label { line: Box::new(line), at: point(left, self.y), high: self.desk.px(24.) });
        }
        let more = if shut.is_some() && !calm { side + self.desk.px(8.) } else { px(0.) };
        self.width -= more;
        self.row(&rows[0], rows[0].content, head, left);
        self.width += more;
        if !closed {
            self.body(&rows[1..], left);
        }
        self.width += pad;
        self.y += self.desk.px(if calm { 2. } else { 10. });
        if calm && !closed && rows.len() > 1 {
            let area = Bounds::new(point(side / 2., mark.bottom() + self.desk.px(4.)), size(px(1.), self.y - mark.bottom() - self.desk.px(6.)));
            self.decos.push(Deco::Fill { area, color: c.track.into(), round: px(0.) });
        } else if !calm {
            self.back(Bounds::new(point(px(0.), start), size(self.width, self.y - start)), color.opacity(0.1));
        }
        self.y += self.desk.px(4.);
    }

    fn fold_spot(&mut self, area: Bounds<Pixels>, at: usize) {
        self.decos.push(Deco::Hot { area: area.dilate(self.desk.px(5.)), act: Act::Fold(at) });
    }

    fn body(&mut self, rows: &[Line], left: Pixels) {
        let bare = rows.iter().map(|line| &self.text[line.content..line.range.end]).collect::<Vec<_>>().join("\n");
        let inner = lines(&bare);
        let mut index = 0;
        while index < rows.len() {
            let (own, row) = (&inner[index], &rows[index]);
            let end = index + inner[index..].iter().take_while(|next| own.grouped() && next.grouped() && next.group == own.group).count().max(1);
            let whole = row.content..rows[end - 1].range.end;
            if own.grouped() && !self.active(&whole) {
                let line = Line { range: whole, ..row.clone() };
                let text = &bare[own.range.start..inner[end - 1].range.end];
                self.framed(&line, left, |lay| lay.inner(text, left, lay.width - left));
            } else if own.grouped() {
                let cast = Cast::code(self.desk.colors.text.into());
                for row in &rows[index..end] {
                    let shaped = self.desk.shape(&self.text[row.content..row.range.end], cast, Some(self.width - left), Mode::Raw);
                    let high = shaped.size.height;
                    self.put(row.content..row.range.end, point(left, self.y), shaped, Some(self.width - left));
                    self.y += high;
                }
            } else {
                let block = if matches!(own.block, Block::Callout { .. }) || own.hidden() { Block::Text } else { own.block.clone() };
                let content = row.content + own.content - own.range.start;
                self.single(&Line { range: row.content..row.range.end, content, block, group: row.group, callout: None }, left);
            }
            index = end;
        }
    }
}

fn kind_of(kind: &str, c: &crate::theme::Colors) -> (Hsla, &'static str, &'static str) {
    match kind {
        "section" => (c.text.into(), "down", t("Section")),
        "tip" | "hint" | "tipp" => (c.ok.into(), "bulb", t("Tip")),
        "success" | "check" | "done" => (c.ok.into(), "check", t("Done")),
        "warning" | "attention" | "caution" | "achtung" => (c.number.into(), "warn", t("Warning")),
        "danger" | "error" | "bug" | "fail" | "failure" => (c.danger.into(), "warn", t("Danger")),
        "question" | "help" | "faq" | "frage" => (c.number.into(), "help", t("Question")),
        "quote" | "cite" | "zitat" => (c.mid.into(), "quote", t("Quote")),
        "todo" => (c.info.into(), "task", t("Task")),
        "example" | "beispiel" => (c.word.into(), "list", t("Example")),
        "important" | "wichtig" => (c.accent.into(), "fire", t("Important")),
        _ => (c.info.into(), "info", t("Note")),
    }
}
