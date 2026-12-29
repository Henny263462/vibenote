use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use vibenote_core::names::{hidden, natural};

const BIN: &str = "OneNote_RecycleBin";

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Section { name: String, path: PathBuf },
    Pack { name: String, path: PathBuf },
    Folder { name: String, inside: Vec<Source> },
}

impl Source {
    pub fn name(&self) -> &str {
        match self {
            Source::Section { name, .. } | Source::Pack { name, .. } | Source::Folder { name, .. } => name,
        }
    }
}

pub fn find(paths: &[PathBuf]) -> Vec<Source> {
    paths.iter().filter_map(|path| if path.is_dir() { folder(path) } else { file(path) }).collect()
}

fn named(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn file(path: &Path) -> Option<Source> {
    let full = named(path);
    let (stem, ending) = full.rsplit_once('.')?;
    let (name, path) = (bare(stem).to_string(), path.to_path_buf());
    match ending.to_lowercase().as_str() {
        "one" => Some(Source::Section { name, path }),
        "onepkg" => Some(Source::Pack { name, path }),
        "onetoc2" => folder(path.parent()?),
        _ => None,
    }
}

fn bare(stem: &str) -> &str {
    let Some((name, note)) = stem.split_once(".one (") else { return stem };
    if note.ends_with(')') { name } else { stem }
}

fn folder(path: &Path) -> Option<Source> {
    let name = named(path);
    let tables: Vec<PathBuf> = entries(path).into_iter().filter(|path| is_table(path)).collect();
    if let [table] = tables.as_slice() {
        return Some(Source::Pack { name, path: table.to_path_buf() });
    }
    let inside = loose(path);
    (!inside.is_empty()).then_some(Source::Folder { name, inside })
}

fn entries(path: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(path).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).filter(|path| !hidden(&named(path))).collect()
}

fn is_table(path: &Path) -> bool {
    named(path).to_lowercase().ends_with(".onetoc2")
}

pub fn loose(path: &Path) -> Vec<Source> {
    let mut newest: BTreeMap<String, (SystemTime, Source)> = BTreeMap::new();
    let mut inside = Vec::new();
    for entry in entries(path) {
        if entry.is_dir() {
            inside.extend(folder(&entry).filter(|_| named(&entry) != BIN));
            continue;
        }
        let Some(found) = Some(&entry).filter(|entry| !is_table(entry)).and_then(|entry| file(entry)) else { continue };
        let time = entry.metadata().and_then(|about| about.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        if newest.get(found.name()).is_none_or(|(known, _)| *known < time) {
            newest.insert(found.name().to_string(), (time, found));
        }
    }
    inside.extend(newest.into_values().map(|(_, source)| source));
    inside.sort_by(|a, b| natural(a.name(), b.name()));
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn takes_the_newest_backup_of_every_section() {
        let folder = tempfile::tempdir().unwrap();
        let book = folder.path().join("Schule");
        fs::create_dir_all(book.join(BIN)).unwrap();
        fs::write(book.join(BIN).join("Alt.one"), "").unwrap();
        fs::write(book.join("Mathe.one (Am 01.12.2026).one"), "").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        fs::write(book.join("Mathe.one (Am 08.12.2026).one"), "").unwrap();
        fs::write(book.join("Bio (alt).one"), "").unwrap();
        fs::write(book.join("lies mich.txt"), "").unwrap();
        let [Source::Folder { name, inside }] = &find(std::slice::from_ref(&book))[..] else { panic!() };
        assert_eq!(name, "Schule");
        let mathe = Source::Section { name: "Mathe".into(), path: book.join("Mathe.one (Am 08.12.2026).one") };
        assert_eq!(inside[..], [Source::Section { name: "Bio (alt)".into(), path: book.join("Bio (alt).one") }, mathe]);
    }

    #[test]
    fn opens_whole_notebooks_by_their_table() {
        let folder = tempfile::tempdir().unwrap();
        let table = folder.path().join("Notizbuch öffnen.onetoc2");
        fs::write(&table, "").unwrap();
        fs::write(folder.path().join("a.one"), "").unwrap();
        let found = find(std::slice::from_ref(&table));
        assert!(matches!(&found[..], [Source::Pack { path, .. }] if *path == table));
        assert!(find(&[folder.path().join("fehlt.txt")]).is_empty());
    }
}
