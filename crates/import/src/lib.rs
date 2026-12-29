mod board;
mod canvas;
mod excalidraw;
mod hatch;
mod lz;
mod obsidian;
mod onenote;
mod stage;

pub use obsidian::obsidian;
pub use onenote::{backup, onenote};

use anyhow::{Result, anyhow};
use std::sync::atomic::{AtomicUsize, Ordering};
use vibenote_lang::t;

const STACK: usize = 64 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub home: String,
    pub pages: usize,
    pub files: usize,
    pub starred: Vec<String>,
    pub problems: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Count(AtomicUsize);

impl Count {
    pub fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    fn step(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn roomy<T: Send>(work: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().name("import".into()).stack_size(STACK).spawn_scoped(scope, work)?;
        thread.join().map_err(|_| anyhow!(t("The import stopped at an unexpected place")))?
    })
}
