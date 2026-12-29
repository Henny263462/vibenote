#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub text: String,
    pub level: usize,
    pub left: f32,
    pub top: f32,
    pub high: f32,
    pub strokes: Vec<usize>,
}

const DOTS: &[char] = &['•', '·', '∙', '◦', '–', '—', '-', '*', '→'];
const BOXES: &[&str] = &["[]", "[ ]", "□", "☐"];

fn item(text: &str) -> Option<String> {
    if let Some(rest) = BOXES.iter().find_map(|front| text.strip_prefix(front)) {
        return Some(format!("- [ ] {}", rest.trim_start()));
    }
    let rest = text.strip_prefix(DOTS)?;
    let rest = rest.strip_prefix(' ')?.trim_start();
    (!rest.is_empty()).then(|| format!("- {rest}"))
}

pub fn find_dots(strokes: &[Vec<[f32; 2]>], rows: &mut [Row]) {
    let used: Vec<usize> = rows.iter().flat_map(|row| row.strokes.iter().copied()).collect();
    for (place, stroke) in strokes.iter().enumerate().filter(|(place, stroke)| !used.contains(place) && !stroke.is_empty()) {
        let reach = |side: usize| {
            let values = || stroke.iter().map(|spot| spot[side]);
            (values().fold(f32::MAX, f32::min), values().fold(f32::MIN, f32::max))
        };
        let ((left, right), (top, bottom)) = (reach(0), reach(1));
        let mine = rows.iter_mut().find(|row| {
            let (middle, small) = ((top + bottom) / 2., right - left < row.high * 1.2 && bottom - top < row.high * 0.5);
            small && right < row.left && row.left - right < row.high * 2.5 && row.top - row.high * 0.2 < middle && middle < row.top + row.high * 1.2
        });
        if let Some(row) = mine.filter(|row| !row.text.starts_with(DOTS)) {
            row.text = format!("- {}", row.text);
            row.strokes.push(place);
        }
    }
}

pub fn text_of(rows: &[Row]) -> String {
    let mut highs: Vec<f32> = rows.iter().map(|row| row.high).collect();
    highs.sort_by(f32::total_cmp);
    let usual = highs.get(highs.len() / 2).copied().unwrap_or_default();
    let mut out = String::new();
    let mut last: Option<&Row> = None;
    for row in rows {
        if let Some(last) = last {
            out.push('\n');
            let gap = row.top - last.top - last.high;
            if gap > usual * 1.9 || gap < -usual * 2. {
                out.push('\n');
            }
        }
        match item(&row.text) {
            Some(item) => out.push_str(&format!("{}{item}", "\t".repeat(row.level.min(1)))),
            None => out.push_str(&row.text),
        }
        last = Some(row);
    }
    out
}
