use super::Board;
use gpui::{ClipboardEntry, ClipboardItem, Context};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use vibenote_core::ink::{change, round};
use vibenote_core::model::{Item, Kind, Stroke};

#[derive(Default, Serialize, Deserialize)]
struct Clip {
    vibenote: bool,
    page: String,
    items: Vec<Item>,
    texts: BTreeMap<String, String>,
    files: BTreeMap<String, PathBuf>,
    strokes: Vec<Stroke>,
}

impl Board {
    fn clip(&self) -> Clip {
        let items: Vec<Item> = self.page.layout.items.iter().filter(|item| self.picked.items.contains(&item.id)).cloned().collect();
        let texts = items.iter().filter_map(|item| Some((item.src.clone(), self.page.text(item)?.to_string()))).collect();
        let files =
            items.iter().filter(|item| item.kind != Kind::Text).map(|item| (item.src.clone(), self.page.asset(&self.vault, &item.src))).collect();
        let strokes = self.page.strokes.iter().filter(|stroke| self.picked.strokes.contains(&stroke.id)).map(|stroke| (**stroke).clone()).collect();
        Clip { vibenote: true, page: self.page.path.clone(), items, texts, files, strokes }
    }

    pub fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        if let Some(edit) = &self.edit {
            let text = edit.buffer.selected().to_string();
            if text.is_empty() {
                return;
            }
            crate::pocket::text(text, cx);
            if cut {
                self.alter(false, cx, |buffer| buffer.insert(""));
            }
        } else if !self.picked.is_empty() {
            let clip = self.clip();
            let text = clip.texts.values().map(|text| text.trim_end()).collect::<Vec<_>>().join("\n\n");
            crate::pocket::put(ClipboardItem::new_string_with_json_metadata(if text.is_empty() { " ".into() } else { text }, clip), cx);
            if cut {
                self.delete_picked(cx);
            }
        }
    }

    pub fn paste(&mut self, plain: bool, cx: &mut Context<Self>) {
        let Some(item) = crate::pocket::take(cx) else { return };
        let text = item.text().unwrap_or_default();
        if !plain && self.paste_cells(&text, cx) {
            return;
        }
        for entry in item.entries() {
            match entry {
                ClipboardEntry::Image(image) if !plain => {
                    let name = format!("Bild {}.{}", jiff_day(), image.format.mime_type().rsplit('/').next().unwrap_or("png").replace("jpeg", "jpg"));
                    return self.add_data(&name, image.bytes.clone(), cx);
                }
                ClipboardEntry::ExternalPaths(paths) if !plain => return self.add_files(paths.paths().to_vec(), None, cx),
                ClipboardEntry::String(text) => {
                    let clip = text.metadata_json::<Clip>().filter(|clip| clip.vibenote && !plain && !self.is_writing_in_text());
                    if let Some(clip) = clip {
                        return self.paste_clip(clip, cx);
                    }
                }
                _ => {}
            }
        }
        let Some(text) = item.text().map(|text| text.replace("\r\n", "\n")).filter(|text| !text.is_empty()) else { return };
        if self.edit.is_none() {
            if self.is_doc() && (!self.area.contains(&self.mouse) || self.near_main(self.spot(self.mouse))) {
                self.begin_text(cx);
            } else {
                let spot = if self.area.contains(&self.mouse) {
                    super::mouse::snap(self.spot(self.mouse))
                } else {
                    [0., self.content().bottom.max(0.) + 24.]
                };
                self.start(super::Place::Fresh(spot), 0, cx);
            }
        }
        let address = !plain && ["https://", "http://"].iter().any(|front| text.starts_with(front)) && !text.contains(char::is_whitespace);
        self.alter(false, cx, |buffer| {
            if address && !buffer.range().is_empty() && !buffer.selected().contains('\n') {
                let link = format!("[{}]({text})", buffer.selected());
                buffer.insert(&link);
            } else {
                buffer.paste(&text);
            }
        });
    }

    fn is_writing_in_text(&self) -> bool {
        self.edit.as_ref().is_some_and(|edit| matches!(edit.place, super::Place::Item(_) | super::Place::Title))
    }

    fn paste_clip(&mut self, clip: Clip, cx: &mut Context<Self>) {
        self.edit = None;
        self.keep_past(false);
        self.picked.clear();
        let top = clip
            .items
            .iter()
            .map(|item| item.y)
            .chain(clip.strokes.iter().map(|stroke| vibenote_core::ink::frame(stroke).top))
            .fold(f32::MAX, f32::min);
        let down = if clip.page == self.page.path { 24. } else { (self.seen().top + self.seen().high() * 0.2).max(0.) - top };
        let right = if clip.page == self.page.path { 24. } else { 0. };
        let mut z = self.page.top();
        for old in clip.items {
            z += 1;
            let id = match (old.kind, clip.texts.get(&old.src)) {
                (Kind::Text, Some(text)) => self.page.add_text(text, old.x, old.y),
                _ => {
                    let stored = clip.files.get(&old.src).and_then(|path| {
                        let name = path.file_name()?.to_string_lossy().into_owned();
                        if clip.page == self.page.path {
                            Some(old.src.clone())
                        } else {
                            self.page.store_asset(&self.vault, &name, &std::fs::read(path).ok()?).ok()
                        }
                    });
                    let Some(src) = stored else { continue };
                    let item = Item { id: self.page.fresh(), src, ..old.clone() };
                    self.page.layout.items.push(item.clone());
                    item.id
                }
            };
            if let Some(item) = self.page.item_mut(&id) {
                (item.x, item.y, item.w, item.h, item.z) = (old.x + right, round(old.y + down), old.w, old.h, z);
            }
            self.picked.items.insert(id);
        }
        let strokes = Arc::make_mut(&mut self.page.strokes);
        for old in clip.strokes {
            let mut stroke = change(&old, |spot| [spot[0] + right, spot[1] + down], 1.);
            stroke.id = vibenote_core::ids::fresh();
            self.picked.strokes.insert(stroke.id.clone());
            strokes.push(Arc::new(stroke));
        }
        self.touch(cx);
    }

    pub fn twin(&mut self, cx: &mut Context<Self>) {
        if !self.picked.is_empty() {
            let clip = self.clip();
            self.paste_clip(clip, cx);
        }
    }
}

fn jiff_day() -> String {
    vibenote_core::stamp()
}
