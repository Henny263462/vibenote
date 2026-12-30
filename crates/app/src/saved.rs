use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use vibenote_core::model::{Nib, Paper};
use vibenote_spell::Rules;
use vibenote_update::Channel;

const RECENT: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Look {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quill {
    pub nib: Nib,
    pub color: String,
    pub width: f32,
    pub press: bool,
}

impl Default for Quill {
    fn default() -> Self {
        Self { nib: Nib::Pen, color: "auto".into(), width: 2.5, press: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    pub tabs: Vec<String>,
    pub active: Option<usize>,
    pub pair: Option<[usize; 2]>,
    pub starred: Vec<String>,
    pub recent: Vec<String>,
    pub shut: Vec<String>,
    pub kept: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Share {
    pub space: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spelling {
    pub on: bool,
    pub languages: Option<Vec<String>>,
    pub own: BTreeSet<String>,
    pub doubles: bool,
    pub spaces: bool,
    pub capitals: bool,
    pub quotes: bool,
}

impl Default for Spelling {
    fn default() -> Self {
        Self { on: true, languages: None, own: BTreeSet::new(), doubles: true, spaces: true, capitals: true, quotes: true }
    }
}

impl Spelling {
    pub fn rules(&self) -> Rules {
        Rules { words: true, doubles: self.doubles, spaces: self.spaces, capitals: self.capitals }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub look: Look,
    pub accent: String,
    pub tone: String,
    pub language: Option<String>,
    pub letters: f32,
    pub paper: Paper,
    pub book: Option<PathBuf>,
    pub books: Vec<PathBuf>,
    pub desks: BTreeMap<PathBuf, Desk>,
    pub shares: BTreeMap<PathBuf, Share>,
    pub keys: BTreeMap<String, String>,
    pub flipped: BTreeSet<String>,
    pub slim: bool,
    pub share: f32,
    pub fresh: usize,
    pub bells: bool,
    pub morning: i8,
    pub spelling: Spelling,
    pub quills: Vec<Quill>,
    pub quill: usize,
    pub rub_parts: bool,
    pub finger: bool,
    pub ink: String,
    pub glow: String,
    pub side: bool,
    pub side_width: f32,
    pub place: Option<[f32; 4]>,
    pub full: bool,
    pub updates: bool,
    pub channel: Option<Channel>,
    pub print: crate::print::Setup,
}

impl Default for Saved {
    fn default() -> Self {
        let quill = |nib, color: &str, width| Quill { nib, color: color.into(), width, press: true };
        Self {
            look: Look::System,
            accent: "#d9501c".into(),
            tone: "Slate".into(),
            language: None,
            letters: 1.,
            paper: Paper::Dots,
            book: None,
            books: Vec::new(),
            desks: BTreeMap::new(),
            shares: BTreeMap::new(),
            keys: BTreeMap::new(),
            flipped: BTreeSet::new(),
            slim: false,
            share: 0.5,
            fresh: 20,
            bells: true,
            morning: 0,
            spelling: Spelling::default(),
            quills: vec![
                quill(Nib::Pen, "auto", 2.5),
                quill(Nib::Pen, "#d9501c", 2.5),
                quill(Nib::Pen, "#2f7de1", 2.5),
                quill(Nib::Marker, "#ffd14a", 18.),
            ],
            quill: 0,
            rub_parts: false,
            finger: false,
            ink: "#e03131".into(),
            glow: String::new(),
            side: true,
            side_width: 264.,
            place: None,
            full: false,
            updates: true,
            channel: None,
            print: crate::print::Setup::default(),
        }
    }
}

pub fn folder() -> PathBuf {
    match std::env::var_os("VIBENOTE_HOME") {
        Some(folder) => folder.into(),
        None => dirs::data_local_dir().unwrap_or_default().join("VibeNote"),
    }
}

impl Saved {
    pub fn load() -> Self {
        vibenote_core::files::read_json(&folder().join("settings.json")).unwrap_or_default()
    }

    pub fn store(&self) {
        let folder = folder();
        let done =
            std::fs::create_dir_all(&folder).map_err(Into::into).and_then(|()| vibenote_core::files::write_json(&folder.join("settings.json"), self));
        if let Err(error) = done {
            eprintln!("{error:#}");
        }
    }

    pub fn used(&mut self, book: &Path) {
        self.books.retain(|other| other != book);
        self.books.insert(0, book.into());
        self.books.truncate(RECENT);
        self.book = Some(book.into());
    }

    pub fn desk(&mut self) -> &mut Desk {
        let book = self.book.clone().unwrap_or_default();
        self.desks.entry(book).or_default()
    }

    pub fn desk_now(&self) -> Desk {
        self.book.as_ref().and_then(|book| self.desks.get(book)).cloned().unwrap_or_default()
    }
}

impl Desk {
    pub fn visited(&mut self, page: &str) {
        self.recent.retain(|other| other != page);
        self.recent.insert(0, page.into());
        self.recent.truncate(20);
    }

    pub fn moved(&mut self, moved: &[(String, String)]) {
        for list in [&mut self.tabs, &mut self.starred, &mut self.recent, &mut self.shut] {
            list.iter_mut().for_each(|path| *path = vibenote_core::index::follow(path, moved));
        }
    }
}
