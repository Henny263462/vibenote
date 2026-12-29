mod ink;
mod marks;
mod math;
mod media;
mod outline;
mod page;
mod source;
mod symbols;
mod text;
mod walk;

use crate::stage::Stage;
use crate::{Count, Report, roomy};
use anyhow::{Result, bail};
use source::find;
use std::collections::HashMap;
use std::path::PathBuf;
use vibenote_core::files;
use vibenote_core::vault::{Vault, split};
use vibenote_lang::t;
use walk::Walk;

const SCALE: f32 = 1.2;
const HALF: f32 = 48. * SCALE;
const INK: f32 = 96. / 2540. * SCALE;
const BACKUPS: &[&str] = &["Sicherung", "Backup"];

pub fn backup() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft/OneNote");
    let versions = std::fs::read_dir(root).ok()?.flatten().map(|entry| entry.path());
    let mut found: Vec<PathBuf> =
        versions.flat_map(|version| BACKUPS.iter().map(move |name| version.join(name))).filter(|path| path.is_dir()).collect();
    found.sort();
    found.pop()
}

pub fn onenote(vault: &Vault, paths: &[PathBuf], count: &Count) -> Result<Report> {
    roomy(|| bring(vault, paths, count))
}

fn bring(vault: &Vault, paths: &[PathBuf], count: &Count) -> Result<Report> {
    let sources = find(paths);
    if sources.is_empty() {
        bail!(t("There are no OneNote sections in it (.one, .onepkg or .onetoc2)"));
    }
    let stage = Stage::new(vault)?;
    let mut walk = Walk { report: Report::default(), made: Vec::new(), places: HashMap::new(), linked: Vec::new(), root: &stage.place, count };
    let name = match sources.as_slice() {
        [only] => {
            walk.one(only, &stage.place)?;
            if BACKUPS.contains(&only.name()) { "OneNote" } else { only.name() }
        }
        many => {
            walk.all(many, &stage.place)?;
            "OneNote"
        }
    };
    let Walk { mut report, made, places, linked, .. } = walk;
    if report.pages == 0 {
        bail!("{}", report.problems.first().cloned().unwrap_or_else(|| t("There are no pages in it").into()));
    }
    for path in linked {
        let text = files::read_text(&path)?;
        files::write(&path, point(&text, &places).as_bytes())?;
    }
    report.problems.extend(stage.recast(&made));
    report.home = stage.finish(vault, name)?;
    Ok(report)
}

fn point(text: &str, places: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[[@{") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some((id, label, end)) = parts(rest) else { break };
        let target = places.get(id).map(|path| {
            let title = split(path).1;
            let single = places.values().filter(|other| split(other).1 == title).count() < 2;
            if single { title } else { path.as_str() }
        });
        match target {
            Some(target) if target == label => out.push_str(&format!("[[{label}]]")),
            Some(target) => out.push_str(&format!("[[{target}|{label}]]")),
            None => out.push_str(&format!("[[{label}]]")),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn parts(text: &str) -> Option<(&str, &str, usize)> {
    let end = text.find("]]")?;
    let (id, label) = text[3..end].split_once('|')?;
    Some((id, label, end + 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_links_at_the_imported_pages() {
        let places = [("{A}", "Mathe/Seite 1"), ("{B}", "Bio/Seite 1"), ("{C}", "Bio/Zelle")];
        let places = places.into_iter().map(|(id, path)| (id.to_string(), path.to_string())).collect();
        let text = "a [[@{C}|Zelle]] b [[@{A}|dort]] c [[@{X}|Weg]] d";
        assert_eq!(point(text, &places), "a [[Zelle]] b [[Mathe/Seite 1|dort]] c [[Weg]] d");
    }
}
