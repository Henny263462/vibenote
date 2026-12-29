use crate::book::{Book, Told};
use gpui::{Context, Task};
use std::path::PathBuf;
use std::sync::Arc;
use vibenote_core::vault::Vault;
use vibenote_import::{Count, Report, obsidian, onenote};
use vibenote_lang::{many, tf};

pub enum From {
    Obsidian(PathBuf),
    OneNote(Vec<PathBuf>),
}

pub struct Job {
    pub count: Arc<Count>,
    pub done: Option<Result<Report, String>>,
    _task: Task<()>,
}

impl Book {
    pub fn bring(&mut self, from: From, cx: &mut Context<Self>) {
        if self.job.as_ref().is_some_and(|job| job.done.is_none()) {
            return;
        }
        let Some(vault) = self.vault.clone() else { return };
        let count = Arc::new(Count::default());
        let (seen, target) = (count.clone(), vault.clone());
        let work = cx.background_executor().spawn(async move {
            match from {
                From::Obsidian(path) => obsidian(&target, &path, &seen),
                From::OneNote(paths) => onenote(&target, &paths, &seen),
            }
        });
        let task = cx.spawn(async move |this, cx| {
            let done = work.await.map_err(|error| format!("{error:#}"));
            let _ = this.update(cx, |book, cx| book.brought(&vault, done, cx));
        });
        self.job = Some(Job { count, done: None, _task: task });
        cx.notify();
    }

    fn brought(&mut self, vault: &Vault, done: Result<Report, String>, cx: &mut Context<Self>) {
        let here = self.vault.as_ref().is_some_and(|now| now.root == vault.root);
        if let Ok(report) = &done
            && here
        {
            let starred = report.starred.clone();
            self.set(cx, |saved| saved.desk().starred.extend(starred));
            self.tree = Arc::new(vault.tree());
            self.read(cx);
        }
        if let Some(job) = &mut self.job {
            job.done = Some(done);
        }
        cx.emit(Told::Brought);
        cx.notify();
    }
}

pub fn told(report: &Report) -> String {
    let pages = many(report.pages, "1 page", "{} pages");
    let files = if report.files > 0 { tf(" and {}", &[&many(report.files, "1 file", "{} files")]) } else { String::new() };
    tf("Imported {}{}", &[&pages, &files])
}

pub fn summary(book: &Book) -> String {
    match book.job.as_ref().and_then(|job| job.done.as_ref()) {
        Some(Ok(report)) => tf("{} into “{}”", &[&told(report), &report.home]),
        Some(Err(error)) => tf("Import failed: {}", &[&error]),
        None => String::new(),
    }
}
