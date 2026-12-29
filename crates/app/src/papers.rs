use crate::book::{Book, ours};
use gpui::Context;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use vibenote_core::search::{Body, Paper, Papers};
use vibenote_core::vault::Vault;

const TURN: Duration = Duration::from_millis(1500);

fn hash(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn hand(file: &Path) -> Option<String> {
    let sketch = vibenote_core::ink::svg::read(&std::fs::read_to_string(file).ok()?)?;
    let (_, lines) = crate::board::lines_of(sketch.strokes.iter());
    let ready = !lines.is_empty() && vibenote_hand::is_ready();
    ready.then(|| vibenote_hand::read(&lines, false).ok()).flatten().map(|rows| vibenote_hand::text_of(&rows))
}

fn words(file: &Path, stamp: u64) -> String {
    let store = crate::saved::folder().join("texts");
    let front = format!("{:016x}", hash(file));
    let kept = store.join(format!("{front}-{stamp:016x}.txt"));
    if let Ok(text) = std::fs::read_to_string(&kept) {
        return text;
    }
    let drawn = file.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("svg"));
    let look = || if drawn { hand(file) } else { vibenote_dig::text(file) };
    let text = catch_unwind(AssertUnwindSafe(look)).ok().flatten().unwrap_or_default();
    if (drawn || vibenote_dig::is_paged(&file.to_string_lossy())) && std::fs::create_dir_all(&store).is_ok() {
        let old = std::fs::read_dir(&store).into_iter().flatten().flatten().map(|entry| entry.path());
        old.filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&front)))
            .for_each(|path| drop(std::fs::remove_file(path)));
        let _ = std::fs::write(kept, &text);
    }
    text
}

pub fn gather(vault: &Vault, files: &[String], old: &Papers) -> (Papers, bool) {
    let start = Instant::now();
    let (mut papers, mut whole) = (Papers::new(), true);
    for path in files {
        let file = vault.at(path);
        let Ok(info) = std::fs::metadata(&file) else { continue };
        let changed = info.modified().ok();
        let stamp = hash((info.len(), changed.and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())));
        let known = old.get(path).filter(|paper| paper.stamp == stamp);
        if known.is_none() && start.elapsed() > TURN {
            whole = false;
            continue;
        }
        let paper = known.cloned().unwrap_or_else(|| Arc::new(Paper { stamp, changed, body: Body::of(&words(&file, stamp)) }));
        papers.insert(path.clone(), paper);
    }
    (papers, whole)
}

impl Book {
    pub fn dig(&mut self, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.clone() else { return };
        let mut files = self.tree.files.clone();
        files.retain(|file| ours(file));
        let files = Arc::new(files);
        self.digging = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(old) = this.update(cx, |book, _| book.papers.clone()) else { return };
                let (vault, files, known) = (vault.clone(), files.clone(), old.clone());
                let work = cx.background_executor().spawn(async move { gather(&vault, &files, &known) });
                let (papers, whole) = work.await;
                let same = papers.len() == old.len() && papers.iter().all(|(path, paper)| old.get(path).is_some_and(|old| Arc::ptr_eq(old, paper)));
                let done = this.update(cx, |book, cx| {
                    if !same {
                        book.papers = Arc::new(papers);
                        book.round += 1;
                        cx.notify();
                    }
                });
                if whole || done.is_err() {
                    return;
                }
            }
        }));
    }
}
