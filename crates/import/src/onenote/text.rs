use super::marks::Run;
use super::math::{OPEN, Sign, latex};
use onenote_parser::contents::RichText;
use onenote_parser::property::common::ColorRef;
use std::ops::Range;
use vibenote_core::markdown::{Lift, Style, Tint};

const HIDDEN: char = '\u{fddf}';

pub fn runs(text: &RichText) -> Vec<Vec<Run>> {
    let places = places(text.text());
    let edges: Vec<usize> = text.text_run_indices().iter().map(|index| place(&places, *index)).collect();
    let end = text.text().len();
    let formats = text.text_run_formatting();
    let links: Vec<(Range<usize>, String)> =
        text.hyperlinks().iter().map(|link| (place(&places, link.start())..place(&places, link.end()), address(link.target()))).collect();
    let mut signs = signs(text, &edges);
    let mut out = vec![Vec::new()];
    let mut formula: Option<(String, Vec<Sign>)> = None;
    let mut start = 0;
    let base = text.paragraph_style();
    for index in 0..=edges.len() {
        let stop = edges.get(index).copied().unwrap_or(end).clamp(start, end);
        let part = &text.text()[start..stop];
        let format = formats.get(index.min(formats.len().saturating_sub(1)));
        let math = format.is_some_and(|format| format.math_formatting());
        if math {
            let (letters, known) = formula.get_or_insert_with(Default::default);
            letters.push_str(part);
            known.extend(part.chars().filter(|letter| *letter == OPEN).filter_map(|_| signs.pop()));
        } else {
            solve(&mut formula, &mut out);
        }
        let hidden = format.is_some_and(|format| format.hidden()) || part.starts_with(HIDDEN);
        if !math && !hidden && !part.is_empty() {
            let style = format.map_or_else(Style::default, |format| Style {
                bold: format.bold() && !heading(base.style_id()),
                italic: format.italic() && !heading(base.style_id()),
                strike: format.strikethrough(),
                under: format.underline() && !format.hyperlink(),
                marked: matches!(format.highlight(), Some(ColorRef::Manual { .. })),
                code: format.font().is_some_and(typewriter),
                color: tint(format.font_color()).filter(|tint| !heading(base.style_id()) && !format.hyperlink() && !plain(*tint)),
                glow: tint(format.highlight()).filter(|tint| *tint != YELLOW),
                ..Style::default()
            });
            let link = links.iter().find(|(range, _)| range.contains(&start)).map(|(_, link)| link.clone()).filter(|link| !link.is_empty());
            let (part, lift) = match format {
                Some(format) if format.superscript() => raised(part, HIGH, Lift::Up),
                Some(format) if format.subscript() => raised(part, LOW, Lift::Down),
                _ => (part.to_string(), Lift::None),
            };
            let style = Style { lift, ..style };
            for (row, piece) in part.split(['\u{b}', '\n', '\r']).enumerate() {
                if row > 0 {
                    out.push(Vec::new());
                }
                let text: String = piece.chars().filter(|letter| kept(*letter)).map(|letter| if letter == '\u{a0}' { ' ' } else { letter }).collect();
                out.last_mut().into_iter().for_each(|line| line.push(Run { text: text.clone(), style, link: link.clone(), math: false }));
            }
        }
        start = stop;
    }
    solve(&mut formula, &mut out);
    out
}

fn kept(letter: char) -> bool {
    letter == '\t' || !letter.is_control() && !matches!(letter, '\u{fdd0}'..='\u{fdef}' | '\u{fffc}' | '\u{feff}')
}

pub fn heading(style: Option<&str>) -> bool {
    level(style).is_some()
}

pub fn level(style: Option<&str>) -> Option<usize> {
    let number = style?.strip_prefix('h')?.parse().ok()?;
    (1..=6).contains(&number).then_some(number)
}

fn typewriter(font: &str) -> bool {
    let font = font.to_lowercase();
    ["consolas", "courier", "cascadia", "lucida console", "monospace", "source code"].iter().any(|name| font.contains(name))
}

fn places(text: &str) -> Vec<usize> {
    let mut places = Vec::with_capacity(text.len() + 1);
    for (index, letter) in text.char_indices() {
        places.extend(std::iter::repeat_n(index, letter.len_utf16()));
    }
    places.push(text.len());
    places
}

fn place(places: &[usize], index: u32) -> usize {
    places.get(index as usize).or(places.last()).copied().unwrap_or(0)
}

fn signs(text: &RichText, edges: &[usize]) -> Vec<Sign> {
    let objects = text.math_inline_objects();
    let formats = text.text_run_formatting();
    let math = |index: usize| formats.get(index.min(formats.len().saturating_sub(1))).is_some_and(|format| format.math_formatting());
    let numbers: Vec<usize> = (0..=edges.len()).filter(|index| math(*index)).collect();
    let mut found: Vec<Sign> = Vec::new();
    for (index, _) in text.text().match_indices(OPEN) {
        let run = edges.partition_point(|edge| *edge <= index);
        let object = if numbers.len() == objects.len() {
            numbers.binary_search(&run).ok().and_then(|place| objects.get(place))
        } else {
            objects.iter().filter(|object| object.char().is_some()).nth(found.len())
        };
        found.push(object.map_or_else(Sign::default, |object| Sign {
            kind: object.object_type(),
            mark: object.char(),
            right: object.char1(),
            split: object.char2(),
            columns: object.column().unwrap_or(1) as usize,
        }));
    }
    found.reverse();
    found
}

fn solve(formula: &mut Option<(String, Vec<Sign>)>, out: &mut [Vec<Run>]) {
    let Some((text, signs)) = formula.take() else { return };
    let text = latex(&text, &signs);
    if let Some(line) = out.last_mut().filter(|_| !text.is_empty()) {
        line.push(Run { text, math: true, ..Run::default() });
    }
}

fn address(target: &str) -> String {
    let Some(rest) = target.strip_prefix("onenote:") else { return target.trim().into() };
    let id = rest.split_once("page-id=").map(|(_, id)| id.split('&').next().unwrap_or_default());
    match id {
        Some(id) => format!("@{}", id.to_uppercase()),
        None => String::new(),
    }
}

const HIGH: &str = "0⁰1¹2²3³4⁴5⁵6⁶7⁷8⁸9⁹+⁺-⁻−⁻=⁼(⁽)⁾nⁿiⁱ";
const LOW: &str = "0₀1₁2₂3₃4₄5₅6₆7₇8₈9₉+₊-₋−₋=₌(₍)₎aₐeₑoₒxₓnₙiᵢkₖmₘ";

const YELLOW: Tint = Tint([255, 255, 0]);

fn tint(color: Option<ColorRef>) -> Option<Tint> {
    if let Some(ColorRef::Manual { r, g, b }) = color { Some(Tint([r, g, b])) } else { None }
}

fn plain(Tint([r, g, b]): Tint) -> bool {
    let (least, most) = (r.min(g).min(b), r.max(g).max(b));
    most - least < 12 && !(80..=235).contains(&most)
}

fn raised(text: &str, table: &str, lift: Lift) -> (String, Lift) {
    let letters: Vec<char> = table.chars().collect();
    let swap = |letter: char| letters.chunks(2).find(|pair| pair[0] == letter).map(|pair| pair[1]);
    let swapped: Option<String> = text.chars().map(swap).collect();
    swapped.map_or_else(|| (text.into(), lift), |text| (text, Lift::None))
}
