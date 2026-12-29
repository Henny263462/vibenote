use crate::hunspell::Book;
use crate::native::{Native, Tongue};
use crate::shelf::{LIST, files, have};
use crate::words::clean;
use crate::{decide, short};
use std::collections::HashMap;
use std::path::PathBuf;

const MOST: usize = 60_000;

enum Voice {
    Windows(Tongue),
    Book(Box<Book>),
}

pub struct Checker {
    native: Option<Native>,
    folder: PathBuf,
    voices: HashMap<String, Option<Voice>>,
    heard: HashMap<String, HashMap<String, bool>>,
}

impl Checker {
    pub fn new(folder: PathBuf) -> Self {
        Self { native: Native::open(), folder, voices: HashMap::new(), heard: HashMap::new() }
    }

    pub fn windows(&self) -> Vec<String> {
        self.native.as_ref().map(Native::languages).unwrap_or_default()
    }

    pub fn loaded(&self) -> Vec<String> {
        LIST.iter().filter(|listed| have(&self.folder, listed.code)).map(|listed| listed.code.to_string()).collect()
    }

    pub fn forget(&mut self, code: &str) {
        self.voices.remove(code);
        self.heard.remove(code);
    }

    fn voice(&mut self, code: &str) -> Option<&Voice> {
        if !self.voices.contains_key(code) {
            let native = self.native.as_ref().filter(|native| native.languages().iter().any(|own| own == code));
            let tongue = native.and_then(|native| native.tongue(code)).map(Voice::Windows);
            let voice = tongue.or_else(|| {
                let [rules, words] = files(&self.folder, code);
                Book::open(&rules, &words).ok().map(|book| Voice::Book(Box::new(book)))
            });
            self.voices.insert(code.into(), voice);
        }
        self.voices.get(code)?.as_ref()
    }

    pub fn speaks(&mut self, code: &str) -> bool {
        self.voice(code).is_some()
    }

    fn ask(&mut self, code: &str, word: &str) -> bool {
        if let Some(known) = self.heard.get(code).and_then(|heard| heard.get(word)) {
            return *known;
        }
        let known = match self.voice(code) {
            Some(Voice::Windows(tongue)) => tongue.knows(word),
            Some(Voice::Book(book)) => book.knows(word),
            None => true,
        };
        let heard = self.heard.entry(code.into()).or_default();
        if heard.len() > MOST {
            heard.clear();
        }
        heard.insert(word.into(), known);
        known
    }

    pub(crate) fn knows(&mut self, code: &str, word: &str, dot: bool) -> bool {
        if ["uk", "ru", "el"].contains(&short(code)) && word.contains(|letter: char| letter.is_ascii_alphabetic()) {
            return false;
        }
        let word = clean(word);
        if self.ask(code, &word) || (dot || word.contains('.')) && self.ask(code, &format!("{word}.")) {
            return true;
        }
        if word.contains('-') {
            return word.split('-').all(|part| part.chars().count() < 2 || self.ask(code, part));
        }
        match word.rsplit_once('\'') {
            Some((front, end)) if end.chars().count() <= 2 || short(code) != "en" => self.ask(code, front),
            _ => false,
        }
    }

    pub fn suggest(&mut self, code: &str, word: &str) -> Vec<String> {
        let word = clean(word);
        let mut out = match self.voice(code) {
            Some(Voice::Windows(tongue)) => tongue.suggest(&word),
            Some(Voice::Book(book)) => book.suggest(&word),
            None => Vec::new(),
        };
        out.retain(|other| *other != word);
        out.truncate(6);
        out
    }

    pub fn look(&mut self, text: &str, wish: &crate::Wish) -> Vec<crate::Flaw> {
        decide::look(self, text, wish)
    }
}
