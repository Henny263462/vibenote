use gpui::{App, AsyncApp, EntityId, Hsla, Pixels, RenderImage, Rgba, Size, Task, Window, px, size};
use image::{Frame, RgbaImage, imageops::FilterType};
use smallvec::smallvec;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Formula = (Arc<RenderImage>, Size<Pixels>, Pixels);

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    page: u32,
    side: u32,
}

enum State {
    Loading(#[allow(dead_code)] Task<()>),
    Ready(Arc<RenderImage>, Size<Pixels>),
    Broken,
}

#[derive(Default)]
pub struct Pictures {
    files: HashMap<Key, State>,
    last: HashMap<(PathBuf, u32), (Arc<RenderImage>, Size<Pixels>)>,
    formulas: HashMap<(String, bool, u32, u32), Option<Formula>>,
    wanted: Vec<Key>,
    pub round: u64,
}

pub fn to_render(mut image: RgbaImage) -> Arc<RenderImage> {
    image.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
    Arc::new(RenderImage::new(smallvec![Frame::new(image)]))
}

fn load(key: &Key) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
    let ending = key.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if ending == "pdf" {
        return crate::pdf::render(&key.path, key.page, key.side);
    }
    if ending == "svg" {
        return crate::vector::render(&key.path, key.side);
    }
    let reader = image::ImageReader::open(&key.path).ok()?.with_guessed_format().ok()?;
    let image = reader.decode().ok()?;
    let natural = size(px(image.width() as f32), px(image.height() as f32));
    let small = if image.width() > key.side * 5 / 4 {
        let high = (image.height() as u64 * key.side as u64 / image.width() as u64).max(1) as u32;
        image.resize_exact(key.side, high, FilterType::Triangle)
    } else {
        image
    };
    Some((to_render(small.into_rgba8()), natural))
}

impl Pictures {
    pub fn file(&mut self, path: &Path, wide: Pixels, window: &Window) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
        self.page(path, 0, wide, window)
    }

    pub fn page(&mut self, path: &Path, page: u32, wide: Pixels, window: &Window) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
        let side = ((wide.as_f32() * window.scale_factor()).max(1.) as u32).next_power_of_two().clamp(256, 4096);
        let key = Key { path: path.to_path_buf(), page, side };
        match self.files.get(&key) {
            Some(State::Ready(image, natural)) => return Some((image.clone(), *natural)),
            Some(_) => {}
            None if !self.wanted.contains(&key) => self.wanted.push(key.clone()),
            None => {}
        }
        self.last.get(&(key.path, page)).cloned()
    }

    pub fn is_broken(&self, path: &Path) -> bool {
        self.files.iter().any(|(key, state)| key.path == path && matches!(state, State::Broken))
    }

    pub fn fetch(&mut self, view: EntityId, reach: impl Fn(&mut App, &mut dyn FnMut(&mut Pictures)) + Clone + 'static, cx: &App) {
        for key in std::mem::take(&mut self.wanted) {
            let (work, reach, place) = (key.clone(), reach.clone(), key.clone());
            let job = cx.background_executor().spawn(async move { load(&work) });
            let task = cx.spawn(async move |cx: &mut AsyncApp| {
                let found = job.await;
                cx.update(|cx| {
                    reach(cx, &mut |pictures| {
                        pictures.round += 1;
                        let state = match &found {
                            Some((image, natural)) => {
                                pictures.last.insert((place.path.clone(), place.page), (image.clone(), *natural));
                                State::Ready(image.clone(), *natural)
                            }
                            None => State::Broken,
                        };
                        if let Some(State::Loading(task)) = pictures.files.insert(place.clone(), state) {
                            task.detach();
                        }
                    });
                    cx.notify(view);
                });
            });
            self.files.insert(key, State::Loading(task));
        }
    }

    pub fn formula(&mut self, text: &str, display: bool, letters: Pixels, color: Hsla, window: &Window) -> Option<Formula> {
        let rgba = Rgba::from(color);
        let paint = u32::from_be_bytes([rgba.r, rgba.g, rgba.b, rgba.a].map(|part| (part * 255.) as u8));
        let key = (text.to_string(), display, letters.as_f32().to_bits(), paint);
        if self.formulas.len() > 600 {
            self.formulas.clear();
        }
        self.formulas.entry(key).or_insert_with(|| crate::formula::render(text, display, letters, rgba, window.scale_factor())).clone()
    }
}
