mod reading;

pub use reading::{Row, text_of};

use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};
use windows::Foundation::Point;
use windows::UI::Input::Inking::Analysis::{InkAnalysisInkBullet, InkAnalysisLine, InkAnalysisNodeKind, InkAnalysisStrokeKind, InkAnalyzer};
use windows::UI::Input::Inking::{InkRecognizerContainer, InkStrokeBuilder};
use windows::core::Interface;
use windows_collections::{IIterable, IVectorView};

type Job = Box<dyn FnOnce() + Send>;

fn alone<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    static QUEUE: OnceLock<Sender<Job>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (send, jobs) = channel::<Job>();
        std::thread::spawn(move || jobs.into_iter().for_each(|job| drop(catch_unwind(AssertUnwindSafe(job)))));
        send
    });
    let (send, done) = channel();
    queue.send(Box::new(move || drop(send.send(work())))).ok()?;
    done.recv().ok()
}

pub fn is_ready() -> bool {
    alone(find_recognizer).unwrap_or(false)
}

pub fn read(strokes: &[Vec<[f32; 2]>], sure: bool) -> Result<Vec<Row>> {
    let strokes = strokes.to_vec();
    alone(move || read_here(&strokes, sure)).context("handwriting")?
}

fn find_recognizer() -> bool {
    InkRecognizerContainer::new().and_then(|all| all.GetRecognizers()?.Size()).is_ok_and(|count| count > 0)
}

struct Sorter {
    analyzer: InkAnalyzer,
    places: HashMap<u32, usize>,
}

impl Sorter {
    fn run(strokes: &[Vec<[f32; 2]>], picked: impl Iterator<Item = usize>, writing: bool) -> Result<Self> {
        let (builder, analyzer) = (InkStrokeBuilder::new()?, InkAnalyzer::new()?);
        let mut places = HashMap::new();
        for place in picked {
            let points: Vec<Point> = strokes[place].iter().map(|[x, y]| Point { X: *x, Y: *y }).collect();
            let made = builder.CreateStroke(&IIterable::<Point>::from(points))?;
            analyzer.AddDataForStroke(&made)?;
            if writing {
                analyzer.SetStrokeDataKind(made.Id()?, InkAnalysisStrokeKind::Writing)?;
            }
            places.insert(made.Id()?, place);
        }
        if !places.is_empty() {
            analyzer.AnalyzeAsync()?.join()?;
        }
        Ok(Self { analyzer, places })
    }

    fn strokes(&self, ids: IVectorView<u32>) -> impl Iterator<Item = usize> {
        ids.into_iter().filter_map(|id| self.places.get(&id).copied())
    }

    fn drawn(&self) -> Result<HashSet<usize>> {
        let mut out = HashSet::new();
        for node in self.analyzer.AnalysisRoot()?.FindNodes(InkAnalysisNodeKind::InkDrawing)? {
            out.extend(self.strokes(node.GetStrokeIds()?));
        }
        Ok(out)
    }

    fn rows(&self) -> Result<Vec<Row>> {
        let mut rows = Vec::new();
        for node in self.analyzer.AnalysisRoot()?.FindNodes(InkAnalysisNodeKind::Line)? {
            let line: InkAnalysisLine = node.cast()?;
            let area = line.BoundingRect()?;
            let mut row = Row {
                text: line.RecognizedText()?.to_string_lossy().trim().to_string(),
                level: line.IndentLevel()?.clamp(0, 6) as usize,
                left: area.X,
                top: area.Y,
                high: area.Height,
                strokes: self.strokes(line.GetStrokeIds()?).collect(),
            };
            let home = node.Parent()?;
            if home.Kind()? == InkAnalysisNodeKind::ListItem {
                for mate in home.Children()?.into_iter().filter(|mate| mate.Kind().is_ok_and(|kind| kind == InkAnalysisNodeKind::InkBullet)) {
                    let bullet: InkAnalysisInkBullet = mate.cast()?;
                    row.text = format!("{} {}", bullet.RecognizedText()?.to_string_lossy().trim(), row.text);
                    row.strokes.extend(self.strokes(bullet.GetStrokeIds()?));
                }
            }
            rows.push(row);
        }
        rows.retain(|row| !row.text.is_empty());
        Ok(rows)
    }
}

fn read_here(strokes: &[Vec<[f32; 2]>], sure: bool) -> Result<Vec<Row>> {
    let all = || (0..strokes.len()).filter(|place| !strokes[*place].is_empty());
    let drawn = Sorter::run(strokes, all(), false)?.drawn()?;
    let rows = Sorter::run(strokes, all().filter(|place| !drawn.contains(place)), true)?.rows()?;
    let mut rows = if rows.is_empty() && sure { Sorter::run(strokes, all(), true)?.rows()? } else { rows };
    reading::find_dots(strokes, &mut rows);
    Ok(rows)
}

#[cfg(test)]
mod tests;
