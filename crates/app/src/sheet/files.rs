use super::lay::{Lay, lay};
use super::shape::{Cast, Mode};
use super::{Act, Chunk, Deco};
use gpui::{Bounds, Hsla, Pixels, point, px, rgb, size};
use std::path::Path;
use vibenote_dig::{Sort, ending, is_paged, sort_of};
use vibenote_lang::{t, tf};

const TALL: f32 = 620.;

pub fn vibenote_picture(name: &str) -> bool {
    ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"].contains(&ending(name).as_str())
}

pub fn is_shown(name: &str) -> bool {
    is_paged(name) || matches!(ending(name).as_str(), "csv" | "tsv")
}

pub fn badge(name: &str) -> (Hsla, String, &'static str) {
    let ending = ending(name);
    let (color, sort) = match (sort_of(name), ending.as_str()) {
        (Sort::Pdf, _) => (0xd93831, t("PDF document")),
        (Sort::Words, _) => (0x2b6cd4, t("Text document")),
        (Sort::Slides, _) => (0xd2552a, t("Presentation")),
        (Sort::Cells, _) | (_, "csv" | "tsv") => (0x1f8a50, t("Spreadsheet")),
        (_, "mp3" | "wav" | "m4a" | "ogg" | "flac") => (0x8b5cf6, t("Audio")),
        (_, "mp4" | "mov" | "mkv" | "avi" | "webm") => (0xc0369a, t("Video")),
        (_, "zip" | "rar" | "7z" | "gz" | "tar") => (0xb7791f, t("Archive")),
        _ => (0x64707d, t("File")),
    };
    (rgb(color).into(), ending.chars().take(4).collect::<String>().to_uppercase(), sort)
}

pub fn size_of(file: &Path) -> String {
    let size = std::fs::metadata(file).map_or(0, |info| info.len()) as f64;
    let show = |value: f64| vibenote_core::calc::show((value * 10.).round() / 10., vibenote_lang::code() == "de");
    match size {
        size if size < 1000. => format!("{size} B"),
        size if size < 1e6 => format!("{} KB", (size / 1e3).round()),
        size if size < 1e9 => format!("{} MB", show(size / 1e6)),
        size => format!("{} GB", show(size / 1e9)),
    }
}

impl Lay<'_, '_> {
    pub fn attachment(&mut self, name: &str, wide: Option<f32>, left: Pixels) {
        let (bare, anchor) = name.split_once('#').unwrap_or((name, ""));
        let file = (self.desk.file)(bare);
        let room = self.width - left;
        let limit = wide.map_or(room, |wide| self.desk.px(wide).min(room));
        if vibenote_picture(bare) && file.is_file() {
            let Some((image, natural)) = self.desk.pictures.file(&file, limit, self.desk.window) else { return self.y += self.desk.px(120.) };
            let natural = natural.map(|side| px(side.as_f32() * self.desk.zoom));
            let wide = if wide.is_some() { limit } else { natural.width.min(room) };
            let high = natural.height * (wide / natural.width.max(px(1.)));
            let area = Bounds::new(point(left, self.y + self.desk.px(4.)), size(wide, high));
            self.decos.push(Deco::Picture { area, image });
            self.y += high + self.desk.px(8.);
        } else if is_shown(bare) && file.is_file() {
            let first = anchor.strip_prefix("page=").and_then(|page| page.parse::<usize>().ok()).unwrap_or(1).max(1) - 1;
            self.viewer(bare, &file, first, limit, left);
        } else if let Some((title, text)) = (self.desk.excerpt)(name) {
            self.note(name, &title, &text, left);
        } else {
            self.file_card(bare, left);
        }
    }

    pub fn file_card(&mut self, name: &str, left: Pixels) {
        let c = self.desk.colors;
        let file = (self.desk.file)(name);
        if vibenote_core::marks::is_sound(name) && file.is_file() {
            return self.sound(name, left);
        }
        let (gap, high) = (self.desk.px(10.), self.desk.px(54.));
        let wide = self.desk.px(360.).min(self.width - left);
        let area = Bounds::new(point(left, self.y + self.desk.px(4.)), size(wide, high));
        self.panel(area);
        let (_, _, sort) = badge(name);
        let side = self.badge(name, point(area.left() + gap, area.top() + self.desk.px(9.)), 36.);
        let x = area.left() + gap * 2. + side;
        let room = area.right() - gap - x;
        let short = name.rsplit('/').next().unwrap_or(name);
        let head = Cast { weight: 550., size: 14., high: 20., ..Cast::plain(c.text.into()) };
        self.words(short, head, point(x, area.top() + self.desk.px(8.)), room);
        let about = if file.is_file() { format!("{sort} · {}", size_of(&file)) } else { t("Not found").into() };
        self.words(&about, Cast { size: 12., high: 18., ..Cast::plain(c.low.into()) }, point(x, area.top() + self.desk.px(28.)), room);
        self.decos.push(Deco::Hot { area, act: Act::File(name.into()) });
        self.y = area.bottom() + self.desk.px(4.);
    }

    fn panel(&mut self, area: Bounds<Pixels>) {
        let (c, round) = (self.desk.colors, self.desk.px(9.));
        self.decos.push(Deco::Fill { area, color: c.panel.into(), round });
        self.decos.push(Deco::Frame { area, color: c.line.into(), round });
    }

    fn badge(&mut self, name: &str, at: gpui::Point<Pixels>, side: f32) -> Pixels {
        let (color, label, _) = badge(name);
        let area = Bounds::new(at, size(self.desk.px(side), self.desk.px(side)));
        self.decos.push(Deco::Fill { area, color, round: self.desk.px(side * 0.2) });
        let line = self.desk.label(&label, Cast { weight: 700., size: side * 0.29, ..Cast::plain(gpui::white()) });
        let at = point(area.center().x - line.width() / 2., area.top());
        self.decos.push(Deco::Label { line: Box::new(line), at, high: area.size.height });
        area.size.width
    }

    pub(super) fn words(&mut self, text: &str, cast: Cast, at: gpui::Point<Pixels>, room: Pixels) -> Pixels {
        let mut line = self.desk.label(text, cast);
        let mut count = text.chars().count();
        while line.width() > room && count > 4 {
            count = ((count as f32 * (room / line.width())) as usize).clamp(3, count - 1);
            let ends = (count / 3, count - count / 3);
            let back: String = text.chars().skip(text.chars().count() - ends.0).collect();
            line = self.desk.label(&format!("{}…{back}", text.chars().take(ends.1).collect::<String>()), cast);
        }
        let wide = line.width();
        self.decos.push(Deco::Label { line: Box::new(line), at, high: self.desk.px(cast.high) });
        wide
    }

    fn viewer(&mut self, name: &str, file: &Path, first: usize, limit: Pixels, left: Pixels) {
        let c = self.desk.colors;
        let (top, bar, gap) = (self.y + self.desk.px(4.), self.desk.px(38.), self.desk.px(9.));
        let room = limit - gap * 2.;
        let mut inside: Vec<Deco> = Vec::new();
        let mut high = self.desk.px(46.);
        let info = self.desk.pictures.info(file);
        let count = info.as_ref().map_or(0, |info| info.pages.len());
        let page = self.desk.turned.get(name).copied().unwrap_or(first).min(count.saturating_sub(1));
        match &info {
            Some(info) if count > 0 => {
                let tall = self.desk.px(TALL);
                let shown = self.desk.pictures.page(file, page as u32, room.min(tall * 1.8), self.desk.window);
                let ratio = info.pages[page].0 / info.pages[page].1.max(1.);
                let wide = room.min(tall * ratio);
                let area = Bounds::new(point(left + (limit - wide) / 2., top + bar), size(wide, wide / ratio));
                match shown {
                    Some((image, _)) => inside.push(Deco::Picture { area, image }),
                    None => inside.push(Deco::Fill { area, color: c.panel.into(), round: self.desk.px(4.) }),
                }
                high = area.size.height + gap;
                self.pager(name, page, count, left + limit - self.desk.px(44.), Bounds::new(point(left, top), size(limit, bar)), &mut inside);
            }
            Some(info) if !info.rows.is_empty() || !info.text.is_empty() => {
                let start = std::mem::replace(&mut self.y, top + bar);
                if info.rows.is_empty() {
                    let cast = Cast { size: 13., high: 20., ..Cast::plain(c.mid.into()) };
                    let shaped = self.desk.shape(&info.text, cast, Some(room), Mode::Raw);
                    self.y += shaped.size.height;
                    self.put(usize::MAX..usize::MAX, point(left + gap, top + bar), shaped, Some(room));
                } else {
                    self.inner(table(&info.rows).trim_end(), left + gap, room);
                }
                high = self.y - top - bar + gap;
                self.y = start;
            }
            Some(_) => return self.file_card(name, left),
            None => {
                let line = self.desk.label(t("Preparing the preview …"), Cast { size: 13., ..Cast::plain(c.low.into()) });
                let at = point(left + (limit - line.width()) / 2., top + bar);
                inside.push(Deco::Label { line: Box::new(line), at, high: self.desk.px(40.) });
            }
        }
        let area = Bounds::new(point(left, top), size(limit, bar + high));
        self.back(area, c.code.into());
        let side = self.badge(name, point(left + gap, top + self.desk.px(7.)), 24.);
        let pager = self.desk.px(if count > 1 { 150. } else { 50. });
        let short = name.rsplit('/').next().unwrap_or(name).to_string();
        let cast = Cast { weight: 550., size: 13., high: 38., ..Cast::plain(c.text.into()) };
        self.words(&short, cast, point(left + gap * 2. + side, top), limit - side - gap * 3. - pager);
        let mark = Bounds::new(point(left + limit - self.desk.px(30.), top + self.desk.px(11.)), size(self.desk.px(16.), self.desk.px(16.)));
        inside.push(Deco::Icon { area: mark, name: "arrow", color: c.mid.into() });
        inside.push(Deco::Hot { area: mark.dilate(self.desk.px(6.)), act: Act::File(name.into()) });
        inside.push(Deco::Hot { area, act: Act::Whole(name.into()) });
        self.decos.append(&mut inside);
        self.y = area.bottom() + self.desk.px(6.);
    }

    fn pager(&mut self, name: &str, page: usize, count: usize, right: Pixels, bar: Bounds<Pixels>, out: &mut Vec<Deco>) {
        if count < 2 {
            return;
        }
        let c = self.desk.colors;
        let line = self.desk.label(&tf("{} of {}", &[&(page + 1), &count]), Cast { size: 12.5, ..Cast::plain(c.mid.into()) });
        let (side, wide, gap) = (self.desk.px(16.), line.width(), self.desk.px(8.));
        let y = bar.top() + (bar.size.height - side) / 2.;
        let next = (right - side, "right", (page + 1).min(count - 1));
        let last = (right - side * 2. - wide - gap * 2., "left", page.saturating_sub(1));
        for (x, icon, to) in [next, last] {
            let area = Bounds::new(point(x, y), size(side, side));
            let color: Hsla = if to == page { c.track } else { c.mid }.into();
            out.push(Deco::Icon { area, name: icon, color });
            out.push(Deco::Hot { area: area.dilate(self.desk.px(6.)), act: Act::Turn(name.into(), to) });
        }
        out.push(Deco::Label { line: Box::new(line), at: point(right - side - wide - gap, bar.top()), high: bar.size.height });
    }

    fn note(&mut self, target: &str, title: &str, text: &str, left: Pixels) {
        let c = self.desk.colors;
        let (pad, top) = (self.desk.px(14.), self.y + self.desk.px(4.));
        let room = self.width - left - pad * 2.;
        let head = self.words(title, Cast { weight: 600., ..Cast::plain(c.text.into()) }, point(left + pad, top + pad * 0.6), room);
        self.y = top + pad * 0.6 + self.desk.px(25.);
        self.decos.push(Deco::Hot { area: Bounds::new(point(left, top), size(head + pad * 2., self.y - top)), act: Act::Page(target.into()) });
        self.inner(text, left + pad, room);
        let area = Bounds::new(point(left, top), size(self.width - left, self.y + pad * 0.7 - top));
        self.decos.push(Deco::Frame { area, color: c.line.into(), round: self.desk.px(9.) });
        self.decos.push(Deco::Fill { area: Bounds::new(area.origin, size(self.desk.px(3.), area.size.height)), color: c.main.into(), round: px(0.) });
        self.y = area.bottom() + self.desk.px(4.);
    }

    pub fn inner(&mut self, text: &str, left: Pixels, wide: Pixels) {
        if self.desk.deep > 1 {
            return;
        }
        self.desk.deep += 1;
        let sheet = lay(text, wide, None, self.desk);
        self.desk.deep -= 1;
        let by = point(left, self.y);
        self.lanes.extend(sheet.lanes.into_iter().map(|lane| lane + by));
        self.decos.extend(sheet.decos.into_iter().map(|deco| deco.moved(by)));
        let chunks = sheet.chunks.into_iter();
        self.chunks.extend(chunks.map(|chunk| Chunk { src: usize::MAX..usize::MAX, area: chunk.area + by, text: chunk.text }));
        self.y += sheet.size.height;
    }
}

fn table(rows: &[Vec<String>]) -> String {
    let wide = rows.iter().map(Vec::len).max().unwrap_or(1).clamp(1, 8);
    let cell = |row: &Vec<String>, column: usize| row.get(column).map(|cell| cell.replace('|', "\\|").replace('\n', " ")).unwrap_or_default();
    let line = |row: &Vec<String>| format!("| {} |\n", (0..wide).map(|column| cell(row, column)).collect::<Vec<_>>().join(" | "));
    let mut lines = rows.iter().take(16).map(line);
    format!("{}|{}\n{}", lines.next().unwrap_or_default(), "---|".repeat(wide), lines.collect::<String>())
}
