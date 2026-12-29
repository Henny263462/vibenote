use crate::pictures::to_render;
use gpui::{Pixels, RenderImage, Size, px, size};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree, fontdb::Database};
use std::path::Path;
use std::sync::{Arc, LazyLock};

static FONTS: LazyLock<Arc<Database>> = LazyLock::new(|| {
    let mut fonts = Database::new();
    fonts.load_system_fonts();
    Arc::new(fonts)
});

fn tree(path: &Path) -> Option<Tree> {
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
    let scale = (side as f32 / wide).min(4096. / high);
    let mut map = Pixmap::new((wide * scale).ceil().max(1.) as u32, (high * scale).ceil().max(1.) as u32)?;
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut map.as_mut());
    let mut image = image::RgbaImage::new(map.width(), map.height());
    for (to, from) in image.pixels_mut().zip(map.pixels()) {
        let color = from.demultiply();
        to.0 = [color.red(), color.green(), color.blue(), color.alpha()];
    }
    Some((to_render(image), size(px(wide), px(high))))
}
