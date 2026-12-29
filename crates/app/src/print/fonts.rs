use crate::assets::{INTER, LETTERS};
use crate::theme::{FONT, LOWERED, MONO, RAISED};
use gpui::{FontId, FontStyle, TextSystem};
use krilla::text::{Font, Tag};
use resvg::usvg::fontdb::{Database, Family, ID, Query, Style, Weight};
use std::collections::HashMap;
use std::sync::Arc;
use ttf_parser::Face;

const EMOJI: &str = "Segoe UI Emoji";
const OTHERS: &[&str] = &["Segoe UI", EMOJI, "Segoe UI Symbol", "Microsoft YaHei", "Yu Gothic", "Malgun Gothic", "Nirmala UI"];

#[derive(Clone)]
pub struct Cut {
    pub font: Font,
    pub slant: bool,
}

#[derive(Default)]
pub struct Fonts {
    known: HashMap<FontId, Option<Cut>>,
    others: HashMap<ID, Option<Font>>,
}

fn cut(data: Arc<dyn AsRef<[u8]> + Send + Sync>, index: u32, weight: f32) -> Option<Font> {
    let axes = Face::parse((*data).as_ref(), index).ok()?.variation_axes();
    let axis = axes.into_iter().find(|axis| axis.tag == ttf_parser::Tag::from_bytes(b"wght"));
    match axis {
        Some(axis) => Font::new_variable(data.into(), index, &[(Tag::new(b"wght"), weight.clamp(axis.min_value, axis.max_value))]),
        None => Font::new(data.into(), index),
    }
}

fn system() -> Arc<Database> {
    crate::vector::fonts()
}

fn load(id: ID, weight: f32) -> Option<Font> {
    let (data, index) = system().with_face_data(id, |data, index| (data.to_vec(), index))?;
    cut(Arc::new(data), index, weight)
}

impl Fonts {
    pub fn find(&mut self, id: FontId, texts: &TextSystem) -> Option<Cut> {
        self.known.entry(id).or_insert_with(|| open(texts.get_font_for_id(id)?)).clone()
    }

    pub fn other(&mut self, text: &str) -> Option<Font> {
        let system = system();
        let holds = |id: ID| {
            let wanted = |face: Face| {
                text.chars().filter(|letter| !matches!(*letter as u32, 0x200d | 0xfe0f)).all(|letter| face.glyph_index(letter).is_some())
            };
            system.with_face_data(id, |data, index| Face::parse(data, index).is_ok_and(wanted)).unwrap_or_default()
        };
        let named = OTHERS.iter().filter_map(|name| system.query(&Query { families: &[Family::Name(name)], ..Query::default() }));
        let colored = text.chars().any(|letter| matches!(letter as u32, 0xfe0f | 0x1f000..));
        let emoji = system.query(&Query { families: &[Family::Name(EMOJI)], ..Query::default() }).filter(|_| colored);
        let id = emoji.into_iter().chain(named).chain(system.faces().map(|face| face.id)).find(|id| holds(*id))?;
        self.others.entry(id).or_insert_with(|| load(id, 400.)).clone()
    }
}

fn open(font: gpui::Font) -> Option<Cut> {
    let (weight, slant) = (font.weight.0, font.style != FontStyle::Normal);
    let own = match font.family.as_ref() {
        FONT => Some(INTER),
        MONO => Some(LETTERS[0]),
        RAISED => Some(LETTERS[1]),
        LOWERED => Some(LETTERS[2]),
        _ => None,
    };
    if let Some(data) = own {
        return Some(Cut { font: cut(Arc::new(data), 0, weight)?, slant });
    }
    let style = if slant { Style::Italic } else { Style::Normal };
    let (system, families) = (system(), [Family::Name(&font.family)]);
    let id = system.query(&Query { families: &families, weight: Weight(weight as u16), style, ..Query::default() })?;
    let straight = system.face(id).is_some_and(|face| face.style == Style::Normal);
    Some(Cut { font: load(id, weight)?, slant: slant && straight })
}
