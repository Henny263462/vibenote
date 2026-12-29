use super::marks::{Run, guard, line};
use super::page::Sheet;
use super::text::{level, runs};
use super::{HALF, ink};
use onenote_parser::contents::{Content, NoteTag, Outline, OutlineElement, OutlineItem, RichText, Table};
use onenote_parser::property::rich_text::ParagraphAlignment;
use std::collections::BTreeSet;
use vibenote_core::markdown::{Align, CLOSE, Wrap};

const ROW: f32 = 24.;
const LETTER: f32 = 7.4;

pub struct Writer<'a, 'b> {
    sheet: &'a mut Sheet<'b>,
    lines: Vec<String>,
    counts: Vec<u32>,
    code: bool,
    align: Align,
    at: [f32; 2],
    wide: f32,
}

pub fn write(outline: &Outline, at: [f32; 2], wide: f32, sheet: &mut Sheet) -> String {
    let mut writer = Writer { sheet, lines: Vec::new(), counts: Vec::new(), code: false, align: Align::Left, at, wide };
    writer.items(outline.items(), 0);
    writer.fence(false);
    writer.aligned(Align::Left);
    let text = writer.lines.join("\n");
    text.trim_end().trim_start_matches('\n').to_string()
}

#[derive(Default)]
struct Head {
    mark: String,
    tags: String,
    plain: bool,
}

impl Writer<'_, '_> {
    fn items(&mut self, items: &[OutlineItem], depth: usize) {
        for item in items {
            match item {
                OutlineItem::Group(group) => self.items(group.outlines(), depth + group.child_level().saturating_sub(1) as usize),
                OutlineItem::Element(element) => self.element(element, depth),
            }
        }
    }

    fn element(&mut self, element: &OutlineElement, depth: usize) {
        let mut number = self.count(element, depth);
        for content in element.contents() {
            match content {
                Content::RichText(text) => self.paragraph(text, number.take(), depth),
                Content::Table(table) => self.table(table),
                Content::Image(image) => {
                    let wide = image.layout_max_width().or(image.picture_width()).map(|wide| (wide * HALF).round());
                    if let Some(name) = self.sheet.image(image) {
                        let size = wide.map(|wide| format!("|{wide}")).unwrap_or_default();
                        self.block(format!("{}![[{name}{size}]]", "\t".repeat(depth)));
                    }
                    self.at[1] += image.layout_max_height().or(image.picture_height()).unwrap_or(4.) * HALF;
                }
                Content::EmbeddedFile(file) => {
                    if let Some(name) = self.sheet.file(file) {
                        self.block(format!("{}![[{name}]]", "\t".repeat(depth)));
                    }
                }
                Content::Ink(content) => ink::strokes(content, self.at, &mut self.sheet.strokes),
                _ => self.sheet.lost += 1,
            }
        }
        self.items(element.children(), depth + 1);
    }

    fn count(&mut self, element: &OutlineElement, depth: usize) -> Option<String> {
        self.counts.resize(depth + 1, 0);
        let Some(list) = element.list_contents().first() else {
            self.counts[depth] = 0;
            return None;
        };
        if list.list_format().first() != Some(&'\u{fffd}') {
            self.counts[depth] = 0;
            return Some("- ".into());
        }
        let next = list.list_restart().and_then(|start| u32::try_from(start).ok()).unwrap_or(self.counts[depth] + 1);
        self.counts[depth] = next;
        Some(format!("{next}. "))
    }

    fn head(&self, text: &RichText, mark: Option<String>) -> Head {
        let style = text.paragraph_style().style_id();
        let plain = mark.is_none();
        let mut head = Head { mark: mark.unwrap_or_default(), tags: labels(text.note_tags()), plain };
        if let Some(done) = text.note_tags().iter().find(|tag| is_task(tag)).map(|tag| tag.item_status().completed()) {
            head = Head { mark: if done { "- [x] " } else { "- [ ] " }.into(), plain: false, ..head };
        } else if let Some(level) = level(style) {
            head = Head { mark: format!("{} ", "#".repeat(level)), plain: false, ..head };
        } else if plain && matches!(style, Some("cite" | "quote" | "blockquote")) {
            head = Head { mark: "> ".into(), plain: false, ..head };
        }
        head
    }

    fn paragraph(&mut self, text: &RichText, mark: Option<String>, depth: usize) {
        let code = text.paragraph_style().style_id() == Some("code");
        self.fence(code);
        self.aligned(match text.paragraph_alignment() {
            ParagraphAlignment::Center if depth == 0 && !code => Align::Center,
            ParagraphAlignment::Right if depth == 0 && !code => Align::Right,
            _ => Align::Left,
        });
        let rows = runs(text);
        if code {
            let plain = |row: &Vec<Run>| row.iter().map(|run| run.text.as_str()).collect::<String>();
            return rows.iter().for_each(|row| self.push(format!("{}{}", "\t".repeat(depth), plain(row))));
        }
        let head = self.head(text, mark);
        let heading = head.mark.starts_with('#');
        let front = if heading { String::new() } else { "\t".repeat(depth) };
        for (index, row) in rows.iter().enumerate() {
            let body = line(row, head.plain && rows.len() == 1 && head.tags.is_empty());
            let body = body.trim_end();
            if body.is_empty() && (index > 0 || head.mark.is_empty() || heading) && head.tags.is_empty() {
                self.push(String::new());
                continue;
            }
            let body = if index == 0 { format!("{body}{}", head.tags) } else { body.to_string() };
            let mark = if index == 0 { head.mark.as_str() } else { "" };
            self.push(if mark.is_empty() { guard(format!("{front}{body}")) } else { format!("{front}{mark}{body}") });
        }
        if !text.embedded_objects().is_empty() {
            let spot = [self.at[0] + depth as f32 * ROW, self.at[1] - ROW];
            let high = ink::flow(text, spot, &mut self.sheet.strokes);
            (1..(high / ROW).ceil() as usize).for_each(|_| self.push(String::new()));
        }
    }

    fn table(&mut self, table: &Table) {
        self.fence(false);
        self.aligned(Align::Left);
        let columns = table.contents().iter().map(|row| row.contents().len()).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        let mut below = Vec::new();
        self.space();
        for (index, row) in table.contents().iter().enumerate() {
            let mut cells: Vec<String> = Vec::new();
            for cell in row.contents() {
                let mut parts = Vec::new();
                cell.contents().iter().for_each(|element| self.cell(element, &mut parts, &mut below));
                cells.push(parts.join(" "));
            }
            cells.resize(columns, String::new());
            self.push(format!("| {} |", cells.join(" | ")));
            if index == 0 {
                self.lines.push(format!("|{}", " --- |".repeat(columns)));
            }
        }
        self.lines.push(String::new());
        below.into_iter().for_each(|line| self.block(line));
    }

    fn cell(&mut self, element: &OutlineElement, parts: &mut Vec<String>, below: &mut Vec<String>) {
        for content in element.contents() {
            match content {
                Content::RichText(text) => {
                    let done = text.note_tags().iter().find(|tag| is_task(tag)).map(|tag| tag.item_status().completed());
                    parts.extend(done.map(|done| if done { "☑" } else { "☐" }.to_string()));
                    let tags = labels(text.note_tags());
                    for mut row in runs(text) {
                        for run in &mut row {
                            run.text = if run.math { run.text.replace("\\|", "\\Vert ").replace('|', "\\vert ") } else { run.text.clone() };
                        }
                        let plain = row.iter().all(|run| run.link.as_ref().is_none_or(|link| !link.starts_with('@')));
                        let text = line(&row, false);
                        let text = if plain { text.replace('|', "\\|") } else { text };
                        parts.extend(Some(format!("{}{}", text.trim(), tags)).filter(|text| !text.is_empty()));
                    }
                    if !text.embedded_objects().is_empty() {
                        ink::flow(text, self.at, &mut self.sheet.strokes);
                    }
                }
                Content::Table(table) => {
                    for cell in table.contents().iter().flat_map(|row| row.contents()) {
                        cell.contents().iter().for_each(|element| self.cell(element, parts, below));
                    }
                }
                Content::Image(image) => below.extend(self.sheet.image(image).map(|name| format!("![[{name}]]"))),
                Content::EmbeddedFile(file) => below.extend(self.sheet.file(file).map(|name| format!("![[{name}]]"))),
                Content::Ink(content) => ink::strokes(content, self.at, &mut self.sheet.strokes),
                _ => self.sheet.lost += 1,
            }
        }
        self.deeper(element.children(), parts, below);
    }

    fn deeper(&mut self, items: &[OutlineItem], parts: &mut Vec<String>, below: &mut Vec<String>) {
        for item in items {
            match item {
                OutlineItem::Group(group) => self.deeper(group.outlines(), parts, below),
                OutlineItem::Element(element) => self.cell(element, parts, below),
            }
        }
    }

    fn aligned(&mut self, align: Align) {
        if self.align == align {
            return;
        }
        if self.align != Align::Left {
            self.lines.extend([String::new(), CLOSE.into(), String::new()]);
        }
        if align != Align::Left {
            self.lines.extend([Wrap::Align(align).open(), String::new()]);
        }
        self.align = align;
    }

    fn block(&mut self, line: String) {
        self.fence(false);
        self.aligned(Align::Left);
        self.lines.push(line);
    }

    fn space(&mut self) {
        if self.lines.last().is_some_and(|line| !line.is_empty()) {
            self.push(String::new());
        }
    }

    fn fence(&mut self, open: bool) {
        if self.code != open {
            self.code = open;
            self.push("```".into());
        }
    }

    fn push(&mut self, line: String) {
        let rows = (line.chars().count() as f32 * LETTER / self.wide.max(100.)).ceil().max(1.);
        self.at[1] += rows * ROW;
        self.lines.push(line);
    }
}

fn is_task(tag: &NoteTag) -> bool {
    tag.definition().is_some_and(|definition| definition.shape().is_checkable())
}

fn labels(tags: &[NoteTag]) -> String {
    let named = tags.iter().filter(|tag| !is_task(tag)).filter_map(|tag| tag.definition());
    let labels: BTreeSet<String> = named.map(|definition| label(definition.label())).filter(|label| !label.is_empty()).collect();
    labels.iter().map(|label| format!(" #{label}")).collect()
}

pub fn label(name: &str) -> String {
    let words: String = name.chars().map(|letter| if letter.is_alphanumeric() || letter == '_' { letter } else { ' ' }).collect();
    let label = words.split_whitespace().collect::<Vec<_>>().join("-");
    if label.chars().all(|letter| letter.is_ascii_digit()) { String::new() } else { label }
}
