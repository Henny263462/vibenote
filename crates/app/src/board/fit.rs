use super::Board;
use crate::saved::Saved;
use crate::strips::{PENS, SPLIT, STYLE, label};
use crate::theme::FONT;
use gpui::{TextRun, Window, font, px};

pub const STYLE_WIDE: f32 = 150.;
pub const LABEL_SIZE: f32 = 12.5;
const MORE_WIDE: f32 = 34.;

pub struct Fit {
    pub shown: Vec<&'static str>,
    pub rest: Vec<&'static str>,
    pub labels: bool,
}

pub fn label_wide(text: &str, window: &Window) -> f32 {
    let run = TextRun { len: text.len(), font: font(FONT), color: gpui::black(), background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(text.to_string().into(), px(LABEL_SIZE), &[run], None).width.as_f32()
}

fn cut(ids: &[&'static str], wide: impl Fn(&'static str) -> f32, room: f32) -> usize {
    let total: f32 = ids.iter().map(|id| wide(id)).sum();
    if total <= room {
        return ids.len();
    }
    let mut used = MORE_WIDE;
    ids.iter()
        .position(|id| {
            used += wide(id);
            used > room
        })
        .unwrap_or(ids.len())
}

impl Board {
    pub(super) fn squeeze(&self, strip: &str, ids: Vec<&'static str>, saved: &Saved, window: &Window) -> Fit {
        let room = if self.area.size.width > px(0.) { self.area.size.width } else { window.viewport_size().width }.as_f32() - 18.;
        let plain = |id: &'static str| match id {
            SPLIT => 12.,
            "text.color" | "text.marker" => 45.,
            STYLE => STYLE_WIDE + 1.,
            PENS => (saved.quills.len().min(7) + 1) as f32 * 31.,
            _ => 31.,
        };
        let full = |id: &'static str| plain(id) + label(strip, id).map_or(0., |text| label_wide(text, window) + 13.);
        let labels = ids.iter().map(|id| full(id)).sum::<f32>() <= room;
        let end = if labels { ids.len() } else { cut(&ids, plain, room) };
        let (mut shown, mut rest) = (ids[..end].to_vec(), ids[end..].to_vec());
        while shown.last() == Some(&SPLIT) {
            shown.pop();
        }
        if rest.first() == Some(&SPLIT) {
            rest.remove(0);
        }
        Fit { shown, rest, labels }
    }
}

#[cfg(test)]
mod tests {
    use super::cut;

    #[test]
    fn cuts_what_does_not_fit() {
        let ids = ["a", "b", "c", "d"];
        assert_eq!(cut(&ids, |_| 30., 120.), 4);
        assert_eq!(cut(&ids, |_| 30., 119.), 2);
        assert_eq!(cut(&ids, |_| 30., 20.), 0);
    }
}
