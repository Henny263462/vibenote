use super::{HALF, ink, media, outline, point};
use anyhow::Result;
use jiff::Timestamp;
use onenote_parser::contents::{EmbeddedFile, Image};
use onenote_parser::page::{Page, PageContent};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use vibenote_core::model::{ASSETS, INK, Ink, Item, Kind, LAYOUT, Layout, Stroke};
use vibenote_core::names::{free, slug};
use vibenote_core::{files, ink::round};

const LEFT: f32 = HALF;
const TOP: f32 = 2.4 * HALF;
const WIDE: f32 = 13. * HALF;

pub struct Sheet<'a> {
    pub strokes: Vec<Stroke>,
    pub files: usize,
    pub lost: usize,
    place: &'a Path,
    items: Vec<Item>,
}

pub struct Done {
    pub files: usize,
    pub lost: usize,
    pub linked: Vec<PathBuf>,
}

impl Sheet<'_> {
    pub fn image(&mut self, image: &Image) -> Option<String> {
        self.kept(media::image(image, self.place))
    }

    pub fn file(&mut self, file: &EmbeddedFile) -> Option<String> {
        self.kept(media::file(file, self.place))
    }

    fn kept(&mut self, name: Result<String>) -> Option<String> {
        match &name {
            Ok(_) => self.files += 1,
            Err(_) => self.lost += 1,
        }
        name.ok()
    }

    fn put(&mut self, kind: Kind, src: String, at: [f32; 2]) -> &mut Item {
        let mut item = Item::new(kind, src, at[0], at[1]);
        item.z = self.items.len() as i64 + 1;
        let index = self.items.len();
        self.items.push(item);
        &mut self.items[index]
    }
}

pub fn write(page: &Page, title: &str, place: &Path) -> Result<Done> {
    let mut sheet = Sheet { strokes: Vec::new(), files: 0, lost: 0, place, items: Vec::new() };
    let mut linked = Vec::new();
    std::fs::create_dir_all(place)?;
    for content in page.contents() {
        let at = |x: Option<f32>, y: Option<f32>| [x.unwrap_or(1.) * HALF, y.unwrap_or(2.4) * HALF];
        match content {
            PageContent::Outline(content) => {
                let at = at(content.offset_horizontal(), content.offset_vertical());
                let wide = content.layout_max_width().map_or(WIDE, |wide| (wide * HALF).clamp(120., 2400.)).round();
                let text = outline::write(content, at, wide, &mut sheet);
                if text.trim().is_empty() {
                    continue;
                }
                let name = free(place, &slug(point(&text, &HashMap::new()).lines().next().unwrap_or_default()), ".md");
                files::write(&place.join(&name), text.as_bytes())?;
                if text.contains("[[@{") {
                    linked.push(place.join(&name));
                }
                sheet.put(Kind::Text, name, at).w = Some(wide);
            }
            PageContent::Image(content) => {
                let at = at(content.offset_horizontal(), content.offset_vertical());
                let Some(name) = sheet.image(content) else { continue };
                let size = |most: Option<f32>, own: Option<f32>| most.or(own).map(|side| (side * HALF).round());
                let shown = name.rsplit_once('.').is_some_and(|(_, ending)| ["png", "jpg", "jpeg", "gif", "webp", "bmp"].contains(&ending));
                let back = content.is_background();
                let item = sheet.put(if shown { Kind::Image } else { Kind::File }, format!("{ASSETS}/{name}"), at);
                if shown {
                    item.w = size(content.layout_max_width(), content.picture_width());
                    item.h = size(content.layout_max_height(), content.picture_height());
                }
                if back {
                    (item.z, item.locked) = (0, true);
                }
            }
            PageContent::EmbeddedFile(content) => {
                let at = at(content.offset_horizontal(), content.offset_vertical());
                let Some(name) = sheet.file(content) else { continue };
                sheet.put(Kind::File, format!("{ASSETS}/{name}"), at);
            }
            PageContent::Ink(content) => ink::strokes(content, [0., 0.], &mut sheet.strokes),
            _ => sheet.lost += 1,
        }
    }
    let Sheet { mut strokes, files: count, lost, mut items, .. } = sheet;
    settle(&mut items, &mut strokes);
    if !strokes.is_empty() {
        let name = format!("zeichnung{INK}");
        let top = items.iter().map(|item| item.z).max().unwrap_or(0) + 1;
        files::write_json(&place.join(&name), &Ink { format: "vibenote/ink@1".into(), strokes, ..Ink::default() })?;
        items.push(Item { z: top, ..Item::new(Kind::Ink, name, 0., 0.) });
    }
    let time = |seconds: i64| Timestamp::from_second(seconds).ok().filter(|_| seconds > 0);
    let modified = time(page.updated_time().unix_timestamp());
    let created = time(page.created_time().unix_timestamp()).or(modified);
    let now = Layout::default();
    let layout = Layout { title: title.into(), created: created.unwrap_or(now.created), modified: modified.unwrap_or(now.modified), items, ..now };
    files::write_json(&place.join(LAYOUT), &layout)?;
    Ok(Done { files: count, lost, linked })
}

fn settle(items: &mut [Item], strokes: &mut [Stroke]) {
    let spots = || {
        let points = strokes.iter().flat_map(|stroke| stroke.points.iter().map(|point| [point[0], point[1]]));
        items.iter().map(|item| [item.x, item.y]).chain(points)
    };
    let left = spots().map(|spot| spot[0]).fold(LEFT, f32::min);
    let top = spots().map(|spot| spot[1]).fold(TOP, f32::min);
    for item in items.iter_mut() {
        (item.x, item.y) = (round(item.x - left), round(item.y - top));
    }
    for point in strokes.iter_mut().flat_map(|stroke| &mut stroke.points) {
        (point[0], point[1]) = (round(point[0] - left), round(point[1] - top));
    }
}
