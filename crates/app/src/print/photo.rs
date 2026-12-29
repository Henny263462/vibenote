use gpui::RenderImage;
use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, RgbImage, RgbaImage};
use krilla::image::Image;
use std::sync::Arc;

const QUALITY: u8 = 90;

pub fn make(image: &Arc<RenderImage>) -> Option<Image> {
    let size = image.size(0);
    let (wide, high) = (size.width.0 as u32, size.height.0 as u32);
    let mut data = image.as_bytes(0)?.to_vec();
    data.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.swap(0, 2));
    let image = RgbaImage::from_raw(wide, high, data)?;
    if image.pixels().all(|pixel| pixel.0[3] == 255)
        && let Some(photo) = squeeze(&image)
    {
        return Some(photo);
    }
    Some(Image::from_rgba8(image.into_raw(), wide, high))
}

fn squeeze(image: &RgbaImage) -> Option<Image> {
    let plain = RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, _] = image.get_pixel(x, y).0;
        image::Rgb([r, g, b])
    });
    let (mut photo, mut exact) = (Vec::new(), Vec::new());
    let (wide, high) = plain.dimensions();
    JpegEncoder::new_with_quality(&mut photo, QUALITY).write_image(&plain, wide, high, image::ExtendedColorType::Rgb8).ok()?;
    image::codecs::png::PngEncoder::new(&mut exact).write_image(&plain, wide, high, image::ExtendedColorType::Rgb8).ok()?;
    if exact.len() < photo.len() * 2 { Image::from_png(exact.into(), true).ok() } else { Image::from_jpeg(photo.into(), true).ok() }
}
