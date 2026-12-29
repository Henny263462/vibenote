use super::page;
use super::source::{Source, loose};
use crate::stage::meta;
use crate::{Count, Report};
use anyhow::{Result, anyhow};
use onenote_parser::Parser;
use onenote_parser::notebook::Notebook;
use onenote_parser::page::Page;
use onenote_parser::section::{Section, SectionEntry};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use typed_path::TypedPath;
use vibenote_core::files;
use vibenote_core::model::{GROUP, PageRef, SECTION};
use vibenote_core::names::{clean, free};
use vibenote_lang::{many, t};

const DEEPEST: u8 = 4;

pub struct Walk<'a> {
    pub report: Report,
    pub made: Vec<String>,
    pub places: HashMap<String, String>,
    pub linked: Vec<PathBuf>,
    pub root: &'a Path,
    pub count: &'a Count,
}

fn careful<T>(path: &Path, read: impl FnOnce(TypedPath) -> onenote_parser::errors::Result<T>) -> Result<T> {
    let name = path.to_string_lossy();
    let typed = if cfg!(windows) { TypedPath::windows(name.as_ref()) } else { TypedPath::unix(name.as_ref()) };
    let done = catch_unwind(AssertUnwindSafe(|| read(typed)));
    done.map_err(|_| anyhow!(t("the file is damaged")))?.map_err(|error| anyhow!("{error}"))
}

impl Walk<'_> {
    pub fn all(&mut self, sources: &[Source], folder: &Path) -> Result<()> {
        let mut order = Vec::new();
        for source in sources {
            let name = free(folder, &clean(source.name()), "");
            let place = folder.join(&name);
            self.one(source, &place)?;
            if place.exists() {
                order.push(name);
            }
        }
        self.group(folder, order)
    }

    pub fn one(&mut self, source: &Source, place: &Path) -> Result<()> {
        match source {
            Source::Folder { inside, .. } => self.all(inside, place),
            Source::Section { name, path } => match careful(path, |path| Parser::new().parse_section(path)) {
                Ok(section) => self.section(&section, place),
                Err(error) => {
                    self.problem(name, &error);
                    Ok(())
                }
            },
            Source::Pack { name, path } => {
                let table = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("onetoc2"));
                let read = |path: TypedPath| if table { Parser::new().parse_notebook(path) } else { Parser::new().parse_package(path) };
                match careful(path, read) {
                    Ok(book) if table && book.entries().is_empty() => self.all(&path.parent().map(loose).unwrap_or_default(), place),
                    Ok(book) => self.book(&book, place),
                    Err(error) => {
                        self.problem(name, &error);
                        Ok(())
                    }
                }
            }
        }
    }

    fn problem(&mut self, name: &str, error: &anyhow::Error) {
        self.report.problems.push(format!("{name}: {error}"));
    }

    fn book(&mut self, book: &Notebook, place: &Path) -> Result<()> {
        let lost = book.report().warnings().iter().filter(|warning| warning.message().starts_with("failed to import section"));
        self.report.problems.extend(lost.map(|warning| warning.message().replacen("failed to import section ", "", 1)));
        self.entries(book.entries(), place)
    }

    fn entries(&mut self, entries: &[SectionEntry], folder: &Path) -> Result<()> {
        let mut order = Vec::new();
        for entry in entries {
            let title = match entry {
                SectionEntry::Section(section) => section.display_name(),
                SectionEntry::SectionGroup(group) => group.display_name(),
            };
            if title == "OneNote_RecycleBin" {
                continue;
            }
            let name = free(folder, &clean(title), "");
            let place = folder.join(&name);
            match entry {
                SectionEntry::Section(section) => self.section(section, &place)?,
                SectionEntry::SectionGroup(group) => self.entries(group.entries(), &place)?,
            }
            order.push(name);
        }
        self.group(folder, order)
    }

    fn group(&self, folder: &Path, order: Vec<String>) -> Result<()> {
        if order.is_empty() {
            return Ok(());
        }
        let mut about = meta("group");
        about.order = order;
        files::write_json(&folder.join(GROUP), &about)
    }

    fn section(&mut self, section: &Section, place: &Path) -> Result<()> {
        std::fs::create_dir_all(place)?;
        let mut about = meta("section");
        about.color = section.color().map(|color| format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b()));
        let mut deepest = 0;
        for page in section.page_series().iter().flat_map(|series| series.pages()) {
            let title = title(page);
            let dir = free(place, &clean(&title), "");
            let folder = place.join(&dir);
            match catch_unwind(AssertUnwindSafe(|| page::write(page, &dir, &folder))) {
                Ok(done) => self.done(done?, page, &title, &folder),
                Err(_) => {
                    let _ = std::fs::remove_dir_all(&folder);
                    self.problem(&title, &anyhow!(t("the page is damaged")));
                    continue;
                }
            }
            let level = (page.level().max(1) - 1).min(deepest as i32) as u8;
            deepest = (level + 1).min(DEEPEST);
            about.pages.push(PageRef { dir: format!("{dir}.md"), level, ..PageRef::default() });
        }
        files::write_json(&place.join(SECTION), &about)
    }

    fn done(&mut self, done: page::Done, page: &Page, title: &str, folder: &Path) {
        self.count.step();
        self.report.pages += 1;
        self.report.files += done.files;
        self.linked.extend(done.linked);
        if done.lost > 0 {
            let text = many(done.lost, "one element could not be taken over", "{} elements could not be taken over");
            self.report.problems.push(format!("{title}: {text}"));
        }
        if let Ok(path) = folder.strip_prefix(self.root) {
            let path = path.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join("/");
            self.made.push(path.clone());
            self.places.insert(page.link_target_id().to_uppercase(), path);
        }
    }
}

fn title(page: &Page) -> String {
    let title = page.title_text().map(str::trim).filter(|title| !title.is_empty());
    title.map_or_else(|| t("Untitled").into(), |title| title.replace(['[', ']', '#', '^'], " "))
}
