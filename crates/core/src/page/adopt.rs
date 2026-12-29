use super::{TEXT_WIDTH, kind_of};
use crate::model::{ASSETS, Item, Kind};
use crate::names::{hidden, natural};
use std::path::Path;

pub fn adopt(place: &Path, items: &mut Vec<Item>) {
    let mut found = names(place, "");
    found.extend(names(&place.join(ASSETS), "assets/"));
    found.retain(|name| !items.iter().any(|item| item.src == *name || item.src == format!("./{name}")));
    let mut y = items.iter().filter(|item| item.kind != Kind::Ink).map(|item| item.y + item.h.unwrap_or(120.)).fold(0f32, f32::max);
    for name in found {
        let Some(kind) = kind_of(&name) else { continue };
        let ink = kind == Kind::Ink;
        let mut item = Item::new(kind, name, 0., if ink || y == 0. { 0. } else { y + 24. });
        item.z = items.iter().map(|item| item.z).max().unwrap_or(0) + 1;
        if kind == Kind::Text {
            item.w = Some(TEXT_WIDTH);
        }
        if !ink {
            y += if kind == Kind::Text { rows(&place.join(&item.src)) } else { 260. };
        }
        items.push(item);
    }
}

fn rows(file: &Path) -> f32 {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let rows: usize = text.lines().map(|line| 1 + line.chars().count() / 60).sum();
    rows.clamp(1, 400) as f32 * 24. + 24.
}

fn names(folder: &Path, front: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let files = entries.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
    let mut names: Vec<String> = files.map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| !hidden(name)).collect();
    names.sort_by(|a, b| natural(a, b));
    names.into_iter().map(|name| format!("{front}{name}")).collect()
}
