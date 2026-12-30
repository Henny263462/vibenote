use super::{Board, How, Place, Said};
use crate::pictures::paged as paged_file;
use crate::sheet::{is_shown, vibenote_picture};
use gpui::{Context, PathPromptOptions};
use std::path::PathBuf;
use vibenote_core::ink::{Frame, Spot, frame};
use vibenote_core::model::{Item, Kind};
use vibenote_dig::{Sort, ending, is_paged, sort_of};
use vibenote_lang::{t, tf};

struct Got {
    src: String,
    kind: Kind,
    sizes: Vec<(f32, f32)>,
}

const SOUND: f32 = 440.;
const GAP: f32 = 16.;

impl Got {
    fn shown(&self) -> Vec<(f32, f32)> {
        if self.sizes.is_empty() {
            return vec![(320., 56.)];
        }
        let show = |wide: f32| if self.kind == Kind::Pdf { 760. } else { wide.min(640.) };
        self.sizes.iter().map(|&(wide, high)| (show(wide), (high * show(wide) / wide.max(1.)).round())).collect()
    }
}

impl Board {
    fn drop_spot(&self) -> Spot {
        if let Some(edit) = &self.edit {
            match &edit.place {
                Place::Fresh(spot) => return *spot,
                Place::Item(id) => {
                    if let Some(item) = self.page.item(id) {
                        return [item.x, self.frame_of(item).bottom + 24.];
                    }
                }
                Place::Title => {}
            }
        }
        let seen = self.seen();
        if self.is_doc() {
            return [self.column() + 40., seen.top.max(0.).round()];
        }
        [(seen.left + seen.wide() * 0.15).max(0.).round(), (seen.top + seen.high() * 0.2).max(0.).round()]
    }

    pub fn ask_files(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t("Paste").into()) };
        let asked = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let _ = this.update(cx, |board, cx| board.add_files(paths, None, cx));
        })
        .detach();
    }

    pub fn add_files(&mut self, paths: Vec<PathBuf>, spot: Option<Spot>, cx: &mut Context<Self>) {
        if self.is_doc() && paths.iter().any(|path| path.is_file() && is_shown(&path.to_string_lossy())) {
            return cx.emit(Said::Choose(paths, spot));
        }
        self.add_as(paths, spot, How::Pages, cx);
    }

    pub fn add_as(&mut self, paths: Vec<PathBuf>, spot: Option<Spot>, how: How, cx: &mut Context<Self>) {
        if how == How::Pages && paths.iter().any(|path| !matches!(sort_of(&path.to_string_lossy()), Sort::Pdf | Sort::Other | Sort::Plain)) {
            cx.emit(Said::Note(t("Preparing the pages …").into()));
        }
        let files = paths
            .into_iter()
            .filter(|path| path.is_file())
            .map(|path| (path.file_name().unwrap_or_default().to_string_lossy().into_owned(), Err(path)));
        self.add(files.collect(), spot, how, cx);
    }

    pub fn add_data(&mut self, name: &str, data: Vec<u8>, cx: &mut Context<Self>) {
        let (stem, ending) = name.rsplit_once('.').unwrap_or((name, "bin"));
        self.add(vec![(self.page.own_name(stem, ending), Ok(data))], None, How::Attach, cx);
    }

    fn add(&mut self, files: Vec<(String, Result<Vec<u8>, PathBuf>)>, spot: Option<Spot>, how: How, cx: &mut Context<Self>) {
        if self.is_barred(cx) {
            return self.refuse(cx);
        }
        let (page, vault, doc) = (self.page.clone(), self.vault.clone(), self.is_doc());
        let work = cx.background_executor().spawn(async move {
            let mut got = Vec::new();
            for (name, data) in files {
                let data = data.or_else(std::fs::read)?;
                let src = page.store_asset(&vault, &name, &data)?;
                let path = page.asset(&vault, &src);
                let paged = is_paged(&src) && (doc || sort_of(&src) == Sort::Pdf);
                let sizes = match ending(&src).as_str() {
                    _ if paged && how == How::Pages => paged_file(&path).map(|file| crate::pdf::pages(&file)).unwrap_or_default(),
                    _ if paged => Vec::new(),
                    "svg" => crate::vector::measure(&path).into_iter().collect(),
                    _ => image::image_dimensions(&path).map(|(wide, high)| (wide as f32, high as f32)).into_iter().collect(),
                };
                let kind = match () {
                    _ if vibenote_picture(&src) && !sizes.is_empty() => Kind::Image,
                    _ if paged && !sizes.is_empty() => Kind::Pdf,
                    _ => Kind::File,
                };
                got.push(Got { src, kind, sizes });
            }
            anyhow::Ok(got)
        });
        cx.spawn(async move |this, cx| {
            let got = work.await;
            let _ = this.update(cx, |board, cx| match got {
                Ok(got) => board.put_files(got, spot, how, cx),
                Err(error) => cx.emit(Said::Problem(tf("Pasting failed: {}", &[&format!("{error:#}")]))),
            });
        })
        .detach();
    }

    fn put_files(&mut self, got: Vec<Got>, spot: Option<Spot>, how: How, cx: &mut Context<Self>) {
        let under = spot.and_then(|spot| self.text_under(self.dot(spot)));
        let home = under.is_some() || spot.is_none() && matches!(self.edit.as_ref().map(|edit| &edit.place), Some(Place::Item(_)));
        if self.is_doc() && (how == How::Show || home && got.iter().all(|got| got.kind != Kind::Pdf)) {
            match (under, spot) {
                (Some(place), _) if self.edit.as_ref().is_none_or(|edit| edit.place != place) => self.start(place, usize::MAX, cx),
                (None, Some(spot)) => self.start(Place::Fresh(spot), 0, cx),
                (None, None) if !self.is_writing() => self.start(Place::Fresh(self.drop_spot()), 0, cx),
                _ => {}
            }
            let front = |got: &Got| if got.kind == Kind::Image || how == How::Show && is_shown(&got.src) { "!" } else { "" };
            let text: Vec<String> = got.iter().map(|got| format!("{}[[{}]]", front(got), got.src)).collect();
            return self.alter_or_start(cx, |buffer| buffer.put_block(&text.join("\n"), text.join("\n").len()));
        }
        let spot = spot.unwrap_or_else(|| {
            let (wide, high) = got.iter().flat_map(Got::shown).fold((0_f32, 0.), |(wide, high), one| (wide.max(one.0), high + one.1 + GAP));
            self.free_spot(self.drop_spot(), wide, high)
        });
        self.keep_past(false);
        let fresh = matches!(self.edit.as_ref().map(|edit| &edit.place), Some(Place::Fresh(_)));
        if fresh {
            self.edit = None;
        }
        self.finish(cx);
        self.picked.clear();
        let (mut y, mut z) = (spot[1], self.page.top() + 1);
        for got in got {
            if self.is_doc() && vibenote_core::marks::is_sound(&got.src) {
                let id = self.page.add_text(&format!("![[{}]]", got.src), spot[0], y);
                if let Some(item) = self.page.item_mut(&id) {
                    item.w = Some(SOUND);
                }
                self.picked.items.insert(id);
                y += 72. + GAP;
                continue;
            }
            for (index, (wide, high)) in got.shown().into_iter().enumerate() {
                let mut item = Item { id: self.page.fresh(), ..Item::new(got.kind, got.src.clone(), spot[0], y) };
                item.w = Some(wide);
                item.h = Some(high);
                item.z = z;
                item.page = (got.kind == Kind::Pdf).then_some(index as u32 + 1);
                y += high + GAP;
                z += 1;
                self.picked.items.insert(item.id.clone());
                self.page.layout.items.push(item);
            }
        }
        self.tool = super::Tool::Point;
        self.show_spot(spot);
        self.touch(cx);
    }

    fn free_spot(&self, mut spot: Spot, wide: f32, high: f32) -> Spot {
        let items = self.page.layout.items.iter().filter(|item| item.kind != Kind::Ink).map(|item| self.frame_of(item));
        let taken: Vec<Frame> = items.chain(self.page.strokes.iter().map(|stroke| frame(stroke))).collect();
        while let Some(low) = taken.iter().filter(|one| one.meets(&Frame::new(spot[0], spot[1], wide, high))).map(|one| one.bottom).reduce(f32::max) {
            spot[1] = (low + 24.).round();
        }
        spot
    }
}
