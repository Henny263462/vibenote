use anyhow::{Result, anyhow};
use encoding_rs::{Encoding, UTF_8};
use spellbook::Dictionary;
use std::path::Path;

pub struct Book(Dictionary);

fn coding(rules: &[u8]) -> &'static Encoding {
    let text = String::from_utf8_lossy(rules);
    let name = text.lines().find_map(|line| line.trim_start_matches('\u{feff}').strip_prefix("SET ")).unwrap_or("UTF-8").trim();
    let name = if name.starts_with("ISO8859") { name.replacen("ISO8859", "ISO-8859", 1) } else { name.into() };
    Encoding::for_label(name.as_bytes()).unwrap_or(UTF_8)
}

impl Book {
    pub fn open(rules: &Path, words: &Path) -> Result<Self> {
        Self::read(&std::fs::read(rules)?, &std::fs::read(words)?)
    }

    pub fn read(rules: &[u8], words: &[u8]) -> Result<Self> {
        let coding = coding(rules);
        let (rules, words) = (coding.decode(rules).0, coding.decode(words).0);
        Dictionary::new(&rules, &words).map(Self).map_err(|error| anyhow!("{error}"))
    }

    pub fn knows(&self, word: &str) -> bool {
        self.0.check(word)
    }

    pub fn suggest(&self, word: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.0.suggest(word, &mut out);
        out
    }
}
