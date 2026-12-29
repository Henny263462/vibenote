use anyhow::{Result, bail};
use onenote_parser::contents::{EmbeddedFile, Image};
use std::io::Read;
use std::path::Path;
use vibenote_core::files;
use vibenote_core::model::ASSETS;
use vibenote_core::names::{clean, free};
use vibenote_lang::{t, tf};

const SHOWN: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];

pub fn image(image: &Image, place: &Path) -> Result<String> {
    let mut data = Vec::new();
    if let Some(mut source) = image.read() {
        source.read_to_end(&mut data)?;
    }
    let mut kind = kind(&data);
    if kind.is_none_or(|kind| !SHOWN.contains(&kind))
        && let Some(picture) = image.web_picture()
    {
        let mut other = Vec::new();
        picture.read().read_to_end(&mut other)?;
        if let Some(better) = self::kind(&other) {
            (data, kind) = (other, Some(better));
        }
    }
    if data.is_empty() {
        bail!(t("A picture is missing in the OneNote file"));
    }
    let named = image.image_filename().map(clean).unwrap_or_else(|| t("Picture").into());
    let (stem, ending) = named.rsplit_once('.').filter(|(_, ending)| ending.len() < 5).unwrap_or((&named, "bin"));
    let own = image.extension().map(|ending| ending.trim_start_matches('.').to_lowercase()).filter(|ending| !ending.is_empty());
    let ending = kind.map(Into::into).or(own).unwrap_or_else(|| ending.to_lowercase());
    keep(place, stem, &ending, &data)
}

pub fn file(file: &EmbeddedFile, place: &Path) -> Result<String> {
    let mut data = Vec::new();
    file.read().read_to_end(&mut data)?;
    if data.is_empty() && file.size() == 0 {
        bail!(tf("The file {} is missing in the OneNote file", &[&file.filename()]));
    }
    let name = clean(file.filename());
    let (stem, ending) = name.rsplit_once('.').unwrap_or((&name, "bin"));
    keep(place, stem, ending, &data)
}

fn keep(place: &Path, stem: &str, ending: &str, data: &[u8]) -> Result<String> {
    let folder = place.join(ASSETS);
    let stem = stem.replace(['[', ']', '#', '^'], " ");
    let ending = format!(".{ending}");
    if let Ok(old) = std::fs::read(folder.join(format!("{}{ending}", clean(&stem))))
        && old == data
    {
        return Ok(format!("{}{ending}", clean(&stem)));
    }
    let name = free(&folder, &clean(&stem), &ending);
    files::write(&folder.join(&name), data)?;
    Ok(name)
}

pub fn kind(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xff, 0xd8, 0xff, ..] => "jpg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [b'B', b'M', ..] => "bmp",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        [b'%', b'P', b'D', b'F', ..] => "pdf",
        [1, 0, 0, 0, ..] => "emf",
        [0xd7, 0xcd, 0xc6, 0x9a, ..] => "wmf",
        [b'P', b'K', 3, 4, ..] => "xps",
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => "tif",
        _ => return None,
    })
}
