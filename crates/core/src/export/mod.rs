mod html;

use crate::ink::{bounds, frame, outlines};
use crate::model::{Item, Kind, Nib};
use crate::page::{Page, TEXT_WIDTH};
use crate::vault::Vault;
use base64::{Engine, engine::general_purpose::STANDARD};

const STYLE: &str = include_str!("../../assets/export.css");

pub fn to_html(vault: &Vault, page: &Page) -> String {
    let title = escape(&page.layout.title);
    let body = if page.is_simple() { format!("<main>{}</main>", html::render(&page.plain())) } else { board(vault, page) };
    format!(
        "<!doctype html>\n<html lang=\"de\"><meta charset=\"utf-8\"><title>{title}</title><style>{STYLE}</style>\n<h1 class=\"titel\">{title}</h1>\n{body}\n</html>\n"
    )
}

fn board(vault: &Vault, page: &Page) -> String {
    let mut items: Vec<&Item> = page.layout.items.iter().collect();
    items.sort_by_key(|item| item.z);
    let mut out = String::new();
    let (mut wide, mut high) = (800f32, 400f32);
    for item in items {
        let place = format!("left:{}px;top:{}px;width:{}px", item.x, item.y, item.w.unwrap_or(TEXT_WIDTH));
        wide = wide.max(item.x + item.w.unwrap_or(TEXT_WIDTH));
        high = high.max(item.y + item.h.unwrap_or(400.));
        match item.kind {
            Kind::Text => {
                let text = page.text(item).map(|text| html::render(text)).unwrap_or_default();
                out.push_str(&format!("<section style=\"{place}\">{text}</section>\n"));
            }
            Kind::Image => {
                let Ok(data) = std::fs::read(page.asset(vault, &item.src)) else { continue };
                let kind = item.src.rsplit('.').next().unwrap_or("png").to_lowercase().replace("jpg", "jpeg").replace("svg", "svg+xml");
                out.push_str(&format!("<img style=\"{place}\" src=\"data:image/{kind};base64,{}\">\n", STANDARD.encode(data)));
            }
            Kind::Pdf | Kind::File => {
                out.push_str(&format!("<p class=\"datei\" style=\"{place}\">{}</p>\n", escape(crate::vault::split(&item.src).1)));
            }
            Kind::Ink => {}
        }
    }
    let area = page.strokes.iter().map(|stroke| frame(stroke)).fold(bounds([[0., 0.]]), |all, one| all.join(one));
    (wide, high) = (wide.max(area.right), high.max(area.bottom));
    let ink: String = page.strokes.iter().map(|stroke| path(stroke)).collect();
    format!("<div class=\"seite\" style=\"width:{wide}px;height:{high}px\">\n{out}<svg width=\"{wide}\" height=\"{high}\">{ink}</svg></div>")
}

fn path(stroke: &crate::model::Stroke) -> String {
    let color = if stroke.color == "auto" { "currentColor".into() } else { escape(&stroke.color) };
    let list = |spots: Vec<[f32; 2]>| spots.iter().map(|spot| format!("{:.1},{:.1}", spot[0], spot[1])).collect::<Vec<_>>().join(" ");
    let clear = if stroke.tool == Nib::Marker { " opacity=\".4\"" } else { "" };
    if stroke.shape.is_some() {
        let points = list(stroke.points.iter().map(|point| [point[0], point[1]]).collect());
        return format!("<polyline points=\"{points}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\"{clear}/>\n", stroke.width);
    }
    let parts: String = outlines(stroke).into_iter().map(|spots| format!("M{}Z", list(spots))).collect();
    format!("<path d=\"{parts}\" fill=\"{color}\"{clear}/>\n")
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
