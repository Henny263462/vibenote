use crate::assets::INTER;
use crate::pictures::to_render;
use gpui::{AssetSource, Pixels, RenderImage, Size, px, size};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{
    Options, Tree,
    fontdb::{Database, FaceInfo, ID, Language, Source, Stretch, Style, Weight},
};
use std::path::Path;
use std::sync::{Arc, LazyLock};

const NAME: &str = "Inter";

static FONTS: LazyLock<Arc<Database>> = LazyLock::new(|| {
    let mut fonts = own();
    fonts.load_system_fonts();
    Arc::new(fonts)
});

static OWN: LazyLock<Arc<Database>> = LazyLock::new(|| Arc::new(own()));

fn own() -> Database {
    let mut fonts = Database::new();
    for weight in [Weight::NORMAL, Weight::BOLD] {
        fonts.push_face_info(FaceInfo {
            id: ID::dummy(),
            source: Source::Binary(Arc::new(INTER)),
            index: 0,
            families: vec![(NAME.into(), Language::English_UnitedStates)],
            post_script_name: "InterVariable".into(),
            style: Style::Normal,
            weight,
            stretch: Stretch::Normal,
            monospaced: false,
        });
    }
    fonts
}

pub fn fonts() -> Arc<Database> {
    FONTS.clone()
}

pub fn icon(name: &str, color: gpui::Hsla) -> Option<Tree> {
    let data = crate::assets::Assets.load(&format!("icons/{name}.svg")).ok()??;
    let rgba = gpui::Rgba::from(color);
    let [r, g, b] = [rgba.r, rgba.g, rgba.b].map(|part| (part * 255.).round() as u8);
    let color = format!("\"#{r:02x}{g:02x}{b:02x}\"");
    let svg = std::str::from_utf8(&data).ok()?.replace("\"black\"", &color).replace("\"#000\"", &color).replace("\"currentColor\"", &color);
    parse(&svg)
}

pub fn parse(svg: &str) -> Option<Tree> {
    let known = |letter: char| matches!(letter as u32, 0..0x530 | 0x2000..0x2200);
    let fontdb = if svg.chars().all(known) { OWN.clone() } else { FONTS.clone() };
    Tree::from_str(svg, &Options { fontdb, font_family: NAME.into(), ..Options::default() }).ok()
}

pub fn tree(path: &Path) -> Option<Tree> {
    let data = std::fs::read(path).ok()?;
    let words = data.windows(5).any(|word| word == b"<text");
    let folder = path.parent().map(Path::to_path_buf);
    let mut options = Options { resources_dir: folder, ..Options::default() };
    if words {
        options.fontdb = FONTS.clone();
    }
    Tree::from_data(&data, &options).ok()
}

pub fn measure(path: &Path) -> Option<(f32, f32)> {
    let size = tree(path)?.size();
    Some((size.width(), size.height()))
}

pub fn render(path: &Path, side: u32) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
    let tree = tree(path)?;
    let (wide, high) = (tree.size().width(), tree.size().height());
    let image = draw(&tree, side as f32 / wide, [0; 3])?;
    Some((image, size(px(wide), px(high))))
}

pub fn draw(tree: &Tree, scale: f32, back: [u8; 3]) -> Option<Arc<RenderImage>> {
    let (wide, high) = (tree.size().width(), tree.size().height());
    let scale = scale.min(4096. / high).min(4096. / wide);
    let mut map = Pixmap::new((wide * scale).ceil().max(1.) as u32, (high * scale).ceil().max(1.) as u32)?;
    resvg::render(tree, Transform::from_scale(scale, scale), &mut map.as_mut());
    let mut image = image::RgbaImage::new(map.width(), map.height());
    for (to, from) in image.pixels_mut().zip(map.pixels()) {
        let color = from.demultiply();
        let [r, g, b] = if color.alpha() == 0 { back } else { [color.red(), color.green(), color.blue()] };
        to.0 = [r, g, b, color.alpha()];
    }
    Some(to_render(image))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_with_its_own_letters() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 60 30\"><text x=\"5\" y=\"20\" font-family=\"Inter, sans-serif\">Üben</text></svg>";
        let tree = parse(svg).unwrap();
        assert!(tree.root().abs_bounding_box().width() > 20.);
    }
}
