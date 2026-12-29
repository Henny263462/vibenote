use super::{Board, Place, Said};
use crate::sheet::vibenote_picture;
use gpui::{Context, PathPromptOptions};
use std::path::PathBuf;
use vibenote_core::ink::{Frame, Spot, frame};
use vibenote_core::model::{Item, Kind};
use vibenote_lang::{t, tf};

struct Got {
    src: String,
    kind: Kind,
    sizes: Vec<(f32, f32)>,
}

const GAP: f32 = 16.;

impl Got {
    fn shown(&self) -> Vec<(f32, f32)> {
        if self.sizes.is_empty() {
            return vec![(280., 56.)];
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
                Place::Item(id) if !self.page.is_main(id) => {
                    if let Some(item) = self.page.item(id) {
                        return [item.x, self.frame_of(item).bottom + 24.];
                    }
                }
                Place::Title | Place::Item(_) => {}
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
        let files = paths
            .into_iter()
            .filter(|path| path.is_file())
            .map(|path| (path.file_name().unwrap_or_default().to_string_lossy().into_owned(), Err(path)));
        self.add(files.collect(), spot, cx);
    }

    pub fn add_data(&mut self, name: &str, data: Vec<u8>, cx: &mut Context<Self>) {
        self.add(vec![(name.into(), Ok(data))], None, cx);
    }

    fn add(&mut self, files: Vec<(String, Result<Vec<u8>, PathBuf>)>, spot: Option<Spot>, cx: &mut Context<Self>) {
        let (page, vault) = (self.page.clone(), self.vault.clone());
        let work = cx.background_executor().spawn(async move {
            let mut got = Vec::new();
            for (name, data) in files {
                let data = data.or_else(std::fs::read)?;
                let src = page.store_asset(&vault, &name, &data)?;
                let path = page.asset(&vault, &src);
                let sizes = match src.to_lowercase().rsplit('.').next().unwrap_or_default() {
                    "pdf" => crate::pdf::pages(&path),
                    "svg" => crate::vector::measure(&path).into_iter().collect(),
                    _ => image::image_dimensions(&path).map(|(wide, high)| (wide as f32, high as f32)).into_iter().collect(),
                };
                let kind = match () {
                    _ if vibenote_picture(&src) && !sizes.is_empty() => Kind::Image,
                    _ if src.to_lowercase().ends_with(".pdf") && !sizes.is_empty() => Kind::Pdf,
                    _ => Kind::File,
                };
                got.push(Got { src, kind, sizes });
            }
            anyhow::Ok(got)
        });
        cx.spawn(async move |this, cx| {
            let got = work.await;
            let _ = this.update(cx, |board, cx| match got {
                Ok(got) => board.put_files(got, spot, cx),
                Err(error) => cx.emit(Said::Problem(tf("Pasting failed: {}", &[&format!("{error:#}")]))),
            });
        })
        .detach();
    }

    fn put_files(&mut self, got: Vec<Got>, spot: Option<Spot>, cx: &mut Context<Self>) {
        let flows = |spot: Option<Spot>| spot.map_or(got.iter().all(|got| got.kind != Kind::Pdf), |spot| self.near_main(spot));
        if self.is_doc() && flows(spot) {
            let text: Vec<String> = got.iter().map(|got| format!("![[{}]]", got.src)).collect();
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
