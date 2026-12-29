use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

const FORMAT: &str = "vibenote/marks@1";
const BREAK: f32 = 2.5;
const ALIKE: f32 = 0.55;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub at: f32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    format: String,
    pub marks: Vec<Mark>,
    #[serde(skip)]
    live: Option<(String, usize, usize)>,
    #[serde(skip)]
    drawn: f32,
}

const SOUNDS: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "wma", "ogg", "opus"];

pub fn is_sound(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ending)| SOUNDS.contains(&ending.to_lowercase().as_str()))
}

pub fn beside(audio: &Path) -> PathBuf {
    audio.with_extension("marks.json")
}

fn bare(line: &str) -> &str {
    let line = line.trim();
    let line = line.trim_start_matches(['#', '>', ' ']);
    let line = line.strip_prefix("- [ ] ").or(line.strip_prefix("- [x] ")).or(line.strip_prefix("- ")).unwrap_or(line);
    line.trim()
}

fn pairs(text: &str) -> HashMap<(char, char), i32> {
    let letters: Vec<char> = text.chars().flat_map(char::to_lowercase).filter(|letter| !letter.is_whitespace()).collect();
    let mut out = HashMap::new();
    letters.windows(2).for_each(|two| *out.entry((two[0], two[1])).or_default() += 1);
    out
}

fn alike(one: &str, two: &str) -> f32 {
    if one == two {
        return 1.;
    }
    let (one, two) = (pairs(one), pairs(two));
    let all: i32 = one.values().chain(two.values()).sum();
    let same: i32 = one.iter().map(|(pair, count)| two.get(pair).map_or(0, |other| *count.min(other))).sum();
    if all == 0 { 0. } else { 2. * same as f32 / all as f32 }
}

impl Marks {
    pub fn read(audio: &Path) -> Self {
        crate::files::read_json(&beside(audio)).unwrap_or_default()
    }

    pub fn write(&self, audio: &Path) -> anyhow::Result<()> {
        if self.marks.is_empty() {
            return Ok(());
        }
        let whole = Self { format: FORMAT.into(), ..self.clone() };
        crate::files::write(&beside(audio), serde_json::to_string_pretty(&whole)?.as_bytes())
    }

    pub fn typed(&mut self, at: f32, item: &str, row: usize, line: &str) {
        let line = bare(line);
        if line.is_empty() {
            return self.live = None;
        }
        let held = self.live.as_ref().filter(|(old, place, _)| old == item && *place == row).map(|(.., index)| *index);
        let index = held.or_else(|| self.near(line)).unwrap_or_else(|| {
            self.marks.push(Mark { at, ..Mark::default() });
            self.marks.len() - 1
        });
        self.marks[index].text = line.to_string();
        self.live = Some((item.into(), row, index));
    }

    pub fn drew(&mut self, at: f32, id: &str) {
        self.live = None;
        let soon = at - self.drawn < BREAK;
        self.drawn = at;
        match self.marks.last_mut().filter(|mark| soon && !mark.strokes.is_empty()) {
            Some(mark) => mark.strokes.push(id.into()),
            None => self.marks.push(Mark { at, strokes: vec![id.into()], ..Mark::default() }),
        }
    }

    fn near(&self, line: &str) -> Option<usize> {
        let scores = self.marks.iter().enumerate().filter(|(_, mark)| !mark.text.is_empty()).map(|(index, mark)| (index, alike(&mark.text, line)));
        scores.filter(|(_, score)| *score >= ALIKE).max_by(|one, two| one.1.total_cmp(&two.1)).map(|(index, _)| index)
    }

    pub fn at(&self, time: f32) -> Option<usize> {
        self.marks.iter().rposition(|mark| mark.at <= time + 0.05)
    }

    pub fn time_of(&self, line: &str) -> Option<f32> {
        self.near(bare(line)).map(|index| self.marks[index].at)
    }

    pub fn time_of_stroke(&self, id: &str) -> Option<f32> {
        self.marks.iter().find(|mark| mark.strokes.iter().any(|own| own == id)).map(|mark| mark.at)
    }
}

pub fn line_in(text: &str, wanted: &str) -> Option<(Range<usize>, f32)> {
    let mut start = 0;
    let mut best: Option<(Range<usize>, f32)> = None;
    for line in text.split_inclusive('\n') {
        let score = alike(bare(line), wanted);
        if score >= ALIKE && best.as_ref().is_none_or(|(_, old)| score > *old) {
            best = Some((start..start + line.trim_end().len(), score));
        }
        start += line.len();
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_typed_lines() {
        let mut marks = Marks::default();
        marks.typed(2., "a", 0, "Z");
        marks.typed(3., "a", 0, "Zellen");
        marks.typed(4., "a", 1, "");
        marks.typed(5., "a", 1, "- M");
        marks.typed(9., "a", 1, "- Membran schützt");
        marks.drew(12., "s1");
        marks.drew(13., "s2");
        marks.drew(20., "s3");
        marks.typed(25., "a", 1, "- Membran schützt sie");
        let short: Vec<_> = marks.marks.iter().map(|mark| (mark.at, mark.text.as_str(), mark.strokes.len())).collect();
        assert_eq!(short, [(2., "Zellen", 0), (5., "Membran schützt sie", 0), (12., "", 2), (20., "", 1)]);
        assert_eq!((marks.at(1.), marks.at(4.), marks.at(99.)), (None, Some(0), Some(3)));
        assert_eq!(marks.time_of("## Zellen"), Some(2.));
        assert_eq!(marks.time_of("etwas anderes"), None);
        assert_eq!(marks.time_of_stroke("s2"), Some(12.));
        let text = "# Zellen\n\n- [ ] Die Membran schützt sie\n";
        let (found, _) = line_in(text, "Membran schützt sie").unwrap();
        assert_eq!(&text[found], "- [ ] Die Membran schützt sie");
        assert!(line_in(text, "Chemie").is_none());
        assert!(is_sound("Anhänge/Aufnahme 1.M4A") && !is_sound("m4a") && !is_sound("Bild.png"));
    }

    #[test]
    fn stays_beside_the_recording() {
        let folder = tempfile::tempdir().unwrap();
        let audio = folder.path().join("Aufnahme 09.12.m4a");
        assert_eq!(beside(&audio).file_name().unwrap(), "Aufnahme 09.12.marks.json");
        assert!(Marks::read(&audio).marks.is_empty());
        let mut marks = Marks::default();
        marks.typed(1.5, "a", 0, "Hallo");
        marks.write(&audio).unwrap();
        assert_eq!(Marks::read(&audio).marks, marks.marks);
    }
}
