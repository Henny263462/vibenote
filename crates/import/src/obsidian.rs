use crate::canvas::{self, Canvas};
use crate::excalidraw;
use crate::stage::Stage;
use crate::{Count, Report, roomy};
use anyhow::{Result, bail};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use vibenote_core::files;
use vibenote_core::model::NOTEBOOK;
use vibenote_core::names::{free, hidden};
use vibenote_core::vault::{Vault, join, split};
use vibenote_lang::{t, tf};

const OWN: [&str; 3] = [".canvas", ".excalidraw.md", ".excalidraw"];

fn own(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    OWN.into_iter().find(|ending| name.ends_with(ending))
}

pub fn obsidian(vault: &Vault, from: &Path, count: &Count) -> Result<Report> {
    roomy(|| bring(vault, from, count))
}

fn bring(vault: &Vault, from: &Path, count: &Count) -> Result<Report> {
    let (source, target) = (from.canonicalize()?, vault.root.canonicalize()?);
    if target.starts_with(&source) || source.starts_with(&target) {
        bail!(t("This folder already belongs to your notebook"));
    }
    let stage = Stage::new(vault)?;
    let mut copy = Copy { stage: &stage.place, count, report: Report::default(), boards: Vec::new(), notes: Vec::new(), images: HashMap::new() };
    copy.folder(&source, "");
    let Copy { mut report, boards, notes, images, .. } = copy;
    if report.pages == 0 {
        bail!(t("There are no Markdown files in it"));
    }
    let named = |old: &str| old.to_lowercase().trim_end_matches(".md").to_string();
    let names: HashMap<String, String> = boards.iter().map(|(old, new)| (named(old), new.clone())).collect();
    let mut made = Vec::new();
    for (old, new) in &boards {
        let done = if own(old) == Some(OWN[0]) {
            files::read_json::<Canvas>(&source.join(old)).and_then(|board| canvas::write(&board, &stage.place, new, &names))
        } else {
            let near = |link: &str| {
                let spots = [source.join(split(old).0).join(link), source.join(link)];
                spots.into_iter().find(|file| file.is_file()).or_else(|| images.get(&split(link).1.to_lowercase()).map(|file| source.join(file)))
            };
            files::read_text(&source.join(old))
                .and_then(|text| excalidraw::read(&text))
                .and_then(|drawing| excalidraw::write(&drawing, &stage.place, new, &near))
        };
        if done.is_ok() {
            made.push(new.clone());
        }
        if let Err(error) = done {
            let _ = std::fs::remove_dir_all(stage.place.join(new));
            report.pages -= 1;
            report.problems.push(format!("{old}: {error:#}"));
            let _ = std::fs::copy(source.join(old), stage.place.join(old));
        }
        count.step();
    }
    if !names.is_empty() {
        notes.iter().for_each(|note| rename_links(note, &names));
    }
    report.problems.extend(stage.recast(&made));
    boards.iter().for_each(|(old, new)| aged(&source.join(old), &stage.place.join(format!("{new}.md"))));
    let starred = marked(&source.join(".obsidian/bookmarks.json"));
    let starred = starred.into_iter().map(|path| names.get(&path.to_lowercase()).map(|new| format!("{new}.md")).unwrap_or(path));
    let starred: Vec<String> = starred.filter(|path| stage.place.join(path).exists()).collect();
    let name = from.file_name().map_or_else(|| "Obsidian".into(), |name| name.to_string_lossy().into_owned());
    report.home = stage.finish(vault, &name)?;
    report.starred = starred.iter().map(|path| join(&report.home, path)).collect();
    Ok(report)
}

struct Copy<'a> {
    stage: &'a Path,
    count: &'a Count,
    report: Report,
    boards: Vec<(String, String)>,
    notes: Vec<PathBuf>,
    images: HashMap<String, String>,
}

impl Copy<'_> {
    fn folder(&mut self, from: &Path, path: &str) {
        let Ok(entries) = std::fs::read_dir(from) else {
            return self.report.problems.push(tf("{}: cannot be read", &[&path]));
        };
        let mut boards = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let inner = join(path, &name);
            if hidden(&name) || inner == NOTEBOOK {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_symlink() {
                self.report.problems.push(tf("{}: symbolic links are not taken over", &[&inner]));
            } else if kind.is_dir() {
                self.folder(&entry.path(), &inner);
            } else if own(&name).is_some() {
                boards.push(inner);
            } else {
                self.file(&entry.path(), inner);
            }
        }
        for board in boards {
            let ending = own(&board).unwrap_or_default();
            let stem = &board[..board.len() - ending.len()];
            let label = if ending == OWN[0] { "Canvas" } else { "Excalidraw" };
            let name = split(stem).1;
            let folder = self.stage.join(path);
            let taken = folder.join(format!("{name}.md")).exists() || folder.join(name).exists();
            let name = free(&folder, &if taken { format!("{name} ({label})") } else { name.to_string() }, "");
            self.report.pages += 1;
            self.boards.push((board, join(path, &name)));
        }
    }

    fn file(&mut self, from: &Path, inner: String) {
        let place = self.stage.join(&inner);
        let folder = place.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let Err(error) = folder.and_then(|()| std::fs::copy(from, &place)) {
            return self.report.problems.push(format!("{inner}: {error}"));
        }
        aged(from, &place);
        self.count.step();
        if inner.to_lowercase().ends_with(".md") {
            self.report.pages += 1;
            self.notes.push(place);
        } else {
            self.images.insert(split(&inner).1.to_lowercase(), inner);
            self.report.files += 1;
        }
    }
}

fn aged(from: &Path, to: &Path) {
    let Ok(about) = std::fs::metadata(from) else { return };
    let mut times = std::fs::FileTimes::new();
    if let Ok(time) = about.modified() {
        times = times.set_modified(time);
    }
    #[cfg(windows)]
    if let Ok(time) = about.created() {
        times = std::os::windows::fs::FileTimesExt::set_created(times, time);
    }
    if let Ok(file) = std::fs::File::options().write(true).open(to) {
        let _ = file.set_times(times);
    }
}

fn rename_links(note: &Path, names: &HashMap<String, String>) {
    let Ok(text) = std::fs::read_to_string(note) else { return };
    if OWN.iter().any(|own| text.to_lowercase().contains(own)) {
        let _ = files::write(note, relink(&text, names).as_bytes());
    }
}

pub fn relink(text: &str, names: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(length) = rest[start..].find("]]") else { break };
        let inner = &rest[start + 2..start + length];
        let end = inner.find(['|', '#']).unwrap_or(inner.len());
        out.push_str(&rest[..start + 2]);
        match find(&inner[..end], names) {
            Some(new) => {
                out.push_str(&new);
                out.push_str(&inner[end..]);
            }
            None => out.push_str(inner),
        }
        out.push_str("]]");
        rest = &rest[start + length + 2..];
    }
    out.push_str(rest);
    out
}

fn find(target: &str, names: &HashMap<String, String>) -> Option<String> {
    own(target.trim())?;
    let wanted = target.trim().trim_start_matches('/').to_lowercase().trim_end_matches(".md").to_string();
    if let Some(new) = names.get(&wanted) {
        return Some(if wanted.contains('/') { new.clone() } else { split(new).1.into() });
    }
    let tail = format!("/{wanted}");
    let near = names.iter().filter(|(old, _)| old.ends_with(&tail)).min_by_key(|(old, _)| old.len())?;
    Some(split(near.1).1.into())
}

#[derive(Deserialize)]
struct Marks {
    #[serde(default)]
    items: Vec<Mark>,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Mark {
    r#type: String,
    path: String,
    items: Vec<Mark>,
}

fn marked(file: &Path) -> Vec<String> {
    fn walk(marks: Vec<Mark>, out: &mut Vec<String>) {
        for mark in marks {
            if mark.r#type == "file" && !mark.path.is_empty() && !out.contains(&mark.path) {
                out.push(mark.path);
            }
            walk(mark.items, out);
        }
    }
    let mut out = Vec::new();
    walk(files::read_json::<Marks>(file).map(|marks| marks.items).unwrap_or_default(), &mut out);
    out
}

#[cfg(test)]
mod tests;
