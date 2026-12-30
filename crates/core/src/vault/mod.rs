mod edit;
mod older;
mod order;
mod print;
mod trash;
mod tree;

pub use older::Renewed;
pub use print::Print;
pub use trash::Gone;
pub use tree::{Form, Node, blank};

use crate::files;
use crate::model::{NOTEBOOK, Notebook, PRIVATE};
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use vibenote_lang::tf;

const GUIDE: &str = include_str!("../../assets/AGENTS.md");
const OLD: [&str; 6] = [
    include_str!("../../assets/agents-1.md"),
    include_str!("../../assets/agents-2.md"),
    include_str!("../../assets/agents-3.md"),
    include_str!("../../assets/agents-4.md"),
    include_str!("../../assets/agents-5.md"),
    include_str!("../../assets/agents-6.md"),
];

#[derive(Clone, Debug)]
pub struct Vault {
    pub root: PathBuf,
}

impl Vault {
    pub fn create(root: &Path, name: &str) -> Result<Self> {
        std::fs::create_dir_all(root)?;
        let vault = Self { root: root.to_path_buf() };
        if !root.join(NOTEBOOK).exists() {
            let book = Notebook { format: "vibenote/notebook@1".into(), id: crate::ids::fresh(), name: name.into(), ..Notebook::default() };
            files::write_json(&root.join(NOTEBOOK), &book)?;
        }
        if !root.join("AGENTS.md").exists() {
            files::write(&root.join("AGENTS.md"), GUIDE.as_bytes())?;
        }
        Ok(vault)
    }

    pub fn open(root: &Path) -> Result<Self> {
        if !root.is_dir() {
            bail!(tf("{} is not a folder", &[&root.display()]));
        }
        let guide = root.join("AGENTS.md");
        if files::read_text(&guide).is_ok_and(|text| OLD.iter().any(|old| text == old.replace("\r\n", "\n"))) {
            files::write(&guide, GUIDE.as_bytes())?;
        }
        Ok(Self { root: root.to_path_buf() })
    }

    pub fn name(&self) -> String {
        self.given_name().unwrap_or_else(|| self.root.file_name().unwrap_or_default().to_string_lossy().into_owned())
    }

    pub fn given_name(&self) -> Option<String> {
        Some(self.book().name).filter(|name| !name.is_empty())
    }

    pub fn set_name(&self, name: &str) -> Result<()> {
        let mut book = self.book();
        book.name = name.trim().into();
        self.keep_book(book)
    }

    fn book(&self) -> Notebook {
        files::read_json(&self.root.join(NOTEBOOK)).unwrap_or_default()
    }

    fn keep_book(&self, mut book: Notebook) -> Result<()> {
        if book.format.is_empty() {
            book.format = "vibenote/notebook@1".into();
        }
        if book.id.is_empty() {
            book.id = crate::ids::fresh();
        }
        files::write_json(&self.root.join(NOTEBOOK), &book)
    }

    pub fn at(&self, path: &str) -> PathBuf {
        path.split('/').filter(|part| !part.is_empty() && *part != "..").fold(self.root.clone(), |folder, part| folder.join(part))
    }

    pub fn relative(&self, path: &Path) -> Option<String> {
        let parts = path.strip_prefix(&self.root).ok()?;
        Some(parts.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join("/"))
    }

    pub fn private(&self, name: &str) -> PathBuf {
        self.root.join(PRIVATE).join(name)
    }
}

pub fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.into() } else { format!("{folder}/{name}") }
}

pub fn title(path: &str) -> &str {
    let name = split(path).1;
    name.strip_suffix(".md").unwrap_or(name)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod renewal;
