use crate::book::book;
use crate::saved::Saved;
use futures::channel::oneshot;
use gpui::{App, AppContext, Context, Entity, Global, Task};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use vibenote_lang::t;
use vibenote_spell::{Checker, Flaw, LIST, NONE, Strip, Wish, best, drop_book, keep, short};
use vibenote_update::{Count, pull};

const MOST: usize = 40_000;
const FEW: usize = 3;
const PAUSE: Duration = Duration::from_millis(320);
const SOON: Duration = Duration::from_millis(15);
const BEAT: Duration = Duration::from_millis(200);

type Job = Box<dyn FnOnce(&mut Checker) + Send>;

pub struct Load {
    pub code: &'static str,
    pub count: Arc<Count>,
    pub size: u64,
    _task: Task<()>,
}

pub struct Speller {
    jobs: Sender<Job>,
    pub windows: Vec<String>,
    pub loaded: Vec<String>,
    pub load: Option<Load>,
    pub error: Option<String>,
    pub round: u64,
    pub ready: bool,
    known: HashMap<u64, Rc<[Flaw]>>,
    asked: HashSet<u64>,
    queue: Vec<(u64, String)>,
    wish: Arc<Wish>,
    waiting: Option<Task<()>>,
}

struct Shelf(Entity<Speller>);

impl Global for Shelf {}

pub fn speller(cx: &App) -> Entity<Speller> {
    cx.global::<Shelf>().0.clone()
}

pub fn folder() -> PathBuf {
    crate::saved::folder().join("dictionaries")
}

fn hash(text: &str, wish: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    (text, wish).hash(&mut hasher);
    hasher.finish()
}

impl Speller {
    pub fn install(cx: &mut App) {
        let (jobs, work) = channel::<Job>();
        std::thread::spawn(move || {
            let mut checker = Checker::new(folder());
            work.into_iter().for_each(|job| job(&mut checker));
        });
        let entity = cx.new(|cx| {
            let speller = Self {
                jobs,
                windows: Vec::new(),
                loaded: Vec::new(),
                load: None,
                error: None,
                round: 0,
                ready: false,
                known: HashMap::new(),
                asked: HashSet::new(),
                queue: Vec::new(),
                wish: Arc::default(),
                waiting: None,
            };
            speller.refresh(cx);
            speller
        });
        cx.set_global(Shelf(entity));
    }

    pub fn ask<T: Send + 'static>(&self, work: impl FnOnce(&mut Checker) -> T + Send + 'static) -> oneshot::Receiver<T> {
        let (send, answer) = oneshot::channel();
        let _ = self.jobs.send(Box::new(move |checker| drop(send.send(work(checker)))));
        answer
    }

    fn refresh(&self, cx: &mut Context<Self>) {
        let answer = self.ask(|checker| (checker.windows(), checker.loaded()));
        cx.spawn(async move |this, cx| {
            let Ok((windows, loaded)) = answer.await else { return };
            let _ = this.update(cx, |speller, cx| {
                (speller.windows, speller.loaded, speller.ready) = (windows, loaded, true);
                speller.forget();
                cx.notify();
            });
        })
        .detach();
    }

    fn forget(&mut self) {
        self.known.clear();
        self.asked.clear();
        self.round += 1;
    }

    pub fn languages(&self) -> Vec<&str> {
        let more = self.loaded.iter().filter(|code| !self.windows.contains(code));
        self.windows.iter().chain(more).map(String::as_str).collect()
    }

    pub fn active(&self, saved: &Saved) -> Vec<String> {
        let all = self.languages();
        if let Some(chosen) = &saved.spelling.languages {
            return chosen.iter().filter(|code| all.contains(&code.as_str())).cloned().collect();
        }
        let home = vibenote_spell::home();
        let own = if short(&home) == vibenote_lang::code() { home.as_str() } else { vibenote_lang::code() };
        let mut out: Vec<String> = best(all.iter().copied(), own).map(String::from).into_iter().collect();
        if let Some(english) = best(all.iter().copied(), "en-US").filter(|code| !out.iter().any(|own| own == code)) {
            out.push(english.into());
        }
        out
    }

    pub fn wish(&self, page: Option<&str>, saved: &Saved) -> Option<Wish> {
        let spelling = &saved.spelling;
        if !self.ready || !spelling.on || page == Some(NONE) {
            return None;
        }
        let languages = match page {
            Some(code) => best(self.languages().into_iter(), code).map(String::from).into_iter().collect(),
            None => self.active(saved),
        };
        Some(Wish { languages, own: spelling.own.clone(), rules: spelling.rules() })
    }

    pub fn read(&mut self, strips: &[Strip], wish: Wish, cx: &mut Context<Self>) -> Vec<Option<Rc<[Flaw]>>> {
        if *self.wish != wish {
            self.wish = Arc::new(wish);
            self.asked.clear();
            self.queue.clear();
        }
        if self.known.len() > MOST {
            self.known.clear();
            self.asked.clear();
        }
        let mut hasher = DefaultHasher::new();
        (&self.wish.languages, &self.wish.own, self.wish.rules).hash(&mut hasher);
        let stamp = hasher.finish();
        let before = self.queue.len();
        let mut out = Vec::with_capacity(strips.len());
        for strip in strips {
            let key = hash(&strip.text, stamp);
            let found = self.known.get(&key).cloned();
            if found.is_none() && self.asked.insert(key) {
                self.queue.push((key, strip.text.clone()));
            }
            out.push(found);
        }
        if self.queue.len() > before {
            let pause = if self.queue.len() > FEW { SOON } else { PAUSE };
            self.waiting = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(pause).await;
                let _ = this.update(cx, |speller, cx| speller.send(cx));
            }));
        }
        out
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let (queue, wish) = (std::mem::take(&mut self.queue), self.wish.clone());
        let answer = self.ask(move |checker| queue.into_iter().map(|(key, text)| (key, checker.look(&text, &wish))).collect::<Vec<_>>());
        cx.spawn(async move |this, cx| {
            let Ok(found) = answer.await else { return };
            let _ = this.update(cx, |speller, cx| {
                speller.known.extend(found.into_iter().map(|(key, flaws)| (key, flaws.into())));
                speller.round += 1;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn fetch(&mut self, code: &str, cx: &mut Context<Self>) {
        let Some(listed) = LIST.iter().find(|listed| listed.code == code).filter(|_| self.load.is_none()) else { return };
        let (count, code) = (Arc::new(Count::default()), listed.code);
        let seen = count.clone();
        let work = cx.background_executor().spawn(async move {
            let folder = folder();
            std::fs::create_dir_all(&folder)?;
            let loaded = ["aff.part", "dic.part"].map(|ending| folder.join(format!("{code}.{ending}")));
            for ((link, (size, hash)), file) in listed.links().iter().zip([listed.rules, listed.words]).zip(&loaded) {
                pull(link, size, hash, file, &seen)?;
            }
            keep(&folder, code, &loaded)
        });
        let task = cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |speller, cx| {
                speller.load = None;
                match done {
                    Ok(()) => speller.switch(code, true, cx),
                    Err(error) => speller.error = Some(format!("{}: {error:#}", t("The dictionary could not be loaded"))),
                }
                speller.again(code, cx);
            });
        });
        self.error = None;
        self.load = Some(Load { code, count, size: listed.size(), _task: task });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                let going = this.update(cx, |speller, cx| {
                    cx.notify();
                    speller.load.is_some()
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn again(&mut self, code: &'static str, cx: &mut Context<Self>) {
        drop(self.ask(move |checker| checker.forget(code)));
        self.refresh(cx);
        cx.notify();
    }

    pub fn remove(&mut self, code: &str, cx: &mut Context<Self>) {
        let Some(listed) = LIST.iter().find(|listed| listed.code == code) else { return };
        if let Err(error) = drop_book(&folder(), code) {
            self.error = Some(format!("{error:#}"));
        }
        self.switch(listed.code, false, cx);
        self.again(listed.code, cx);
    }

    pub fn switch(&mut self, code: &str, on: bool, cx: &mut Context<Self>) {
        let mut active = self.active(&book(cx).read(cx).saved);
        active.retain(|other| other != code);
        if on {
            active.push(code.into());
        }
        book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.spelling.languages = Some(active)));
        cx.notify();
    }
}

pub fn learn(word: &str, cx: &mut App) {
    let word = word.trim_end_matches('.').to_string();
    book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.spelling.own.extend([word])));
}
