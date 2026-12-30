use crate::bring::Job;
use crate::saved::Saved;
use anyhow::Result;
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global, Task};
use notify::{RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use vibenote_core::index::{Index, relink};
use vibenote_core::search::Papers;
use vibenote_core::vault::{Node, Print, Vault, blank};

pub enum Told {
    Opened,
    Moved(Vec<(String, String)>),
    Gone(String),
    Touched(Vec<String>),
    Problem(String),
    Note(String),
    Brought,
    Called,
}

pub struct Book {
    pub saved: Saved,
    pub vault: Option<Arc<Vault>>,
    pub tree: Arc<Node>,
    pub index: Arc<Index>,
    pub papers: Arc<Papers>,
    pub round: u64,
    pub names: u64,
    pub print: Print,
    reading: Option<Task<()>>,
    pub digging: Option<Task<()>>,
    again: bool,
    waiting: Vec<(String, String)>,
    before: Option<Arc<Index>>,
    ear: Option<(notify::RecommendedWatcher, Task<()>)>,
    storing: Option<Task<()>>,
    pub job: Option<Job>,
    pub opening: Option<PathBuf>,
    pub renewing: Vec<PathBuf>,
    pub barred: bool,
    pub call: Option<vibenote_bell::Link>,
    pub progress: Option<(Arc<AtomicUsize>, usize)>,
}

struct Shelf(Entity<Book>);

impl Global for Shelf {}

impl EventEmitter<Told> for Book {}

pub fn book(cx: &App) -> Entity<Book> {
    cx.global::<Shelf>().0.clone()
}

impl Book {
    pub fn install(cx: &mut App) {
        let saved = Saved::load();
        vibenote_lang::choose(saved.language.as_deref());
        let last = saved.book.clone();
        let entity = cx.new(|_| Self {
            saved,
            vault: None,
            tree: Arc::new(blank(String::new())),
            index: Arc::default(),
            papers: Arc::default(),
            round: 0,
            names: 0,
            print: Print::default(),
            reading: None,
            digging: None,
            again: false,
            waiting: Vec::new(),
            before: None,
            ear: None,
            storing: None,
            job: None,
            opening: None,
            renewing: Vec::new(),
            barred: false,
            call: None,
            progress: None,
        });
        cx.set_global(Shelf(entity.clone()));
        if let Some(last) = last.filter(|last| last.is_dir()) {
            entity.update(cx, |book, cx| book.open(&last, cx));
        }
    }

    pub fn create(&mut self, root: &Path, name: &str, cx: &mut Context<Self>) {
        match Vault::create(root, name) {
            Ok(vault) => self.take(vault, cx),
            Err(error) => self.fail(&error, cx),
        }
    }

    pub fn open(&mut self, root: &Path, cx: &mut Context<Self>) {
        match Vault::open(root) {
            Ok(vault) => self.take(vault, cx),
            Err(error) => self.fail(&error, cx),
        }
    }

    pub fn shut(&mut self, cx: &mut Context<Self>) {
        (self.vault, self.ear, self.reading, self.opening) = (None, None, None, None);
        (self.tree, self.index) = (Arc::new(blank(String::new())), Arc::default());
        self.saved.book = None;
        self.keep(cx);
        cx.emit(Told::Opened);
        cx.notify();
    }

    pub(crate) fn enter(&mut self, vault: Vault, cx: &mut Context<Self>) {
        self.saved.used(&vault.root);
        (self.reading, self.opening) = (None, None);
        self.waiting.clear();
        self.before = None;
        self.tree = Arc::new(vault.tree());
        (self.index, self.papers) = (Arc::default(), Arc::default());
        self.print = vault.print();
        self.vault = Some(Arc::new(vault));
        self.listen(cx);
        self.keep(cx);
        cx.emit(Told::Opened);
        self.read(cx);
    }

    fn listen(&mut self, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.clone() else { return };
        let (send, mut heard) = mpsc::unbounded::<Vec<PathBuf>>();
        let ear = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event
                && !event.kind.is_access()
            {
                let _ = send.unbounded_send(event.paths);
            }
        });
        let Ok(mut ear) = ear else { return };
        if ear.watch(&vault.root, RecursiveMode::Recursive).is_err() {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            while let Some(mut paths) = heard.next().await {
                cx.background_executor().timer(Duration::from_millis(350)).await;
                while let Ok(more) = heard.try_recv() {
                    paths.extend(more);
                }
                let touched: BTreeSet<String> = paths.iter().filter_map(|path| vault.relative(path)).filter(|path| ours(path)).collect();
                if touched.is_empty() {
                    continue;
                }
                let done = this.update(cx, |book, cx| {
                    cx.emit(Told::Touched(touched.into_iter().collect()));
                    book.read(cx);
                });
                if done.is_err() {
                    return;
                }
            }
        });
        self.ear = Some((ear, task));
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.clone() else { return };
        if self.reading.is_some() {
            self.again = true;
            return;
        }
        self.round += 1;
        let (old, moved) = (self.index.clone(), std::mem::take(&mut self.waiting));
        let before = self.before.take().unwrap_or_else(|| old.clone());
        let work = cx.background_executor().spawn(async move {
            let tree = vault.tree();
            let mut index = Index::build(&vault, &tree, &old);
            let mut failed = None;
            if !moved.is_empty() {
                match relink(&vault, &before, &index, &moved) {
                    Ok(0) => {}
                    Ok(_) => index = Index::build(&vault, &tree, &index),
                    Err(error) => failed = Some(format!("{error:#}")),
                }
            }
            (tree, index, failed, vault.print())
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let (tree, index, failed, print) = work.await;
            let _ = this.update(cx, |book, cx| {
                book.reading = None;
                book.round += 1;
                (book.names, book.print) = (names_of(&index), print);
                (book.tree, book.index) = (Arc::new(tree), Arc::new(index));
                if let Some(text) = failed {
                    cx.emit(Told::Problem(text));
                }
                if std::mem::take(&mut book.again) {
                    book.read(cx);
                } else {
                    book.dig(cx);
                }
                cx.notify();
            });
        }));
    }

    pub fn change<T>(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&Vault) -> Result<T>) -> Option<T> {
        let done = self.work(cx, work)?;
        self.read(cx);
        Some(done)
    }

    fn work<T>(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&Vault) -> Result<T>) -> Option<T> {
        if self.barred {
            cx.emit(Told::Note(vibenote_lang::t("You can only read here.").into()));
            return None;
        }
        self.purge(cx, work)
    }

    pub fn purge<T>(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&Vault) -> Result<T>) -> Option<T> {
        let vault = self.vault.clone()?;
        match work(&vault) {
            Ok(done) => {
                (self.tree, self.print) = (Arc::new(vault.tree()), vault.print());
                self.round += 1;
                cx.notify();
                Some(done)
            }
            Err(error) => {
                self.fail(&error, cx);
                None
            }
        }
    }

    pub fn shift(&mut self, path: &str, cx: &mut Context<Self>, work: impl FnOnce(&Vault) -> Result<String>) -> Option<String> {
        let new = self.work(cx, work)?;
        if new != path {
            let moved = vec![(path.to_string(), new.clone())];
            self.before.get_or_insert_with(|| self.index.clone());
            self.waiting.extend(moved.clone());
            self.saved.desk().moved(&moved);
            self.keep(cx);
            cx.emit(Told::Moved(moved));
        }
        self.read(cx);
        Some(new)
    }

    pub fn delete(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.change(cx, |vault| vault.delete(path)).is_some() {
            cx.emit(Told::Gone(path.into()));
        }
    }

    pub fn fail(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        cx.emit(Told::Problem(format!("{error:#}")));
    }

    pub fn set(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Saved)) {
        change(&mut self.saved);
        self.keep(cx);
        cx.notify();
    }

    pub fn keep(&mut self, cx: &mut Context<Self>) {
        self.storing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = this.update(cx, |book, _| book.saved.store());
        }));
    }

    pub fn star(&mut self, path: &str, cx: &mut Context<Self>) {
        self.set(cx, |saved| {
            let starred = &mut saved.desk().starred;
            match starred.iter().position(|other| other == path) {
                Some(index) => drop(starred.remove(index)),
                None => starred.push(path.into()),
            }
        });
    }
}

fn names_of(index: &Index) -> u64 {
    let mut hasher = DefaultHasher::new();
    index.notes.values().for_each(|note| (&note.path, &note.aliases).hash(&mut hasher));
    index.file_names().for_each(|name| name.hash(&mut hasher));
    hasher.finish()
}

pub fn ours(path: &str) -> bool {
    !path.is_empty() && !path.split('/').any(|part| part.starts_with('.')) && !path.ends_with(vibenote_core::files::PARTIAL)
}
