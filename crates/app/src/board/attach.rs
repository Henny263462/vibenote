use super::{Board, Place, Said};
use crate::sheet::{Act, is_shown};
use gpui::{App, Context, MouseDownEvent, Pixels, Point};
use std::path::{Path, PathBuf};
use vibenote_core::model::Kind;
use vibenote_dig::ending;
use vibenote_lang::tf;

const RUNS: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "msi",
    "msp",
    "scr",
    "lnk",
    "pif",
    "reg",
    "hta",
    "cpl",
    "jar",
    "url",
    "scf",
    "inf",
    "gadget",
    "msc",
    "application",
    "appref-ms",
    "msix",
    "appx",
    "py",
    "pyw",
    "chm",
    "library-ms",
    "settingcontent-ms",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Show,
    Pages,
    Attach,
}

#[derive(Clone, Debug)]
pub struct Aimed {
    item: String,
    name: String,
    at: usize,
}

pub fn launch(file: &Path, cx: &App) {
    if RUNS.contains(&ending(&file.to_string_lossy()).as_str()) { cx.reveal_path(file) } else { cx.open_with_system(file) }
}

impl Board {
    pub(super) fn act(&mut self, id: &str, act: Act, event: &MouseDownEvent, cx: &mut Context<Self>) {
        match act {
            Act::Turn(name, page) => {
                self.turned.insert(name, page);
                cx.notify();
            }
            Act::File(name) | Act::Whole(name) => self.open_file(&name, cx),
            Act::Widen(..) | Act::Column(_) | Act::Row(_) | Act::Grow(..) => self.act_table(id, act, event, cx),
            Act::Chart(nth, at) => self.act_chart(id, nth, at, event, cx),
            Act::Fold(at) => self.fold(id, at, cx),
            Act::Jump(at) => self.jump(id, at, cx),
            Act::Sound(name) => self.press_sound(id, &name, event.position, cx),
            Act::When(at) => self.ask_when(id, at, cx),
            Act::Page(_) => {
                self.start(Place::Item(id.into()), self.index_at(&Place::Item(id.into()), event.position), cx);
            }
        }
    }

    fn file(&self, name: &str, cx: &App) -> PathBuf {
        self.book.read(cx).index.asset(&self.vault, &self.page, name)
    }

    fn open_file(&self, name: &str, cx: &mut Context<Self>) {
        let file = self.file(name, cx);
        if file.is_file() {
            launch(&file, cx);
        } else {
            cx.emit(Said::Problem(tf("Not found: {}", &[&name])));
        }
    }

    pub fn open_thing(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(item) = self.page.item(id) {
            self.open_file(&item.src.clone(), cx);
        }
    }

    pub(super) fn aim_at(&mut self, id: &str, act: &Act, at: Point<Pixels>, cx: &mut Context<Self>) {
        let name = match act {
            Act::Page(name) | Act::File(name) | Act::Sound(name) | Act::Whole(name) | Act::Turn(name, _) => name,
            Act::Chart(_, at) => {
                self.finish(cx);
                self.picked.clear();
                return self.charted = Some((id.into(), *at));
            }
            Act::Column(at) | Act::Row(at) | Act::Widen(at, ..) | Act::Grow(at, _) | Act::Fold(at) | Act::Jump(at) | Act::When(at) => {
                return self.start(Place::Item(id.into()), *at, cx);
            }
        };
        self.finish(cx);
        self.picked.clear();
        let at = self.index_at(&Place::Item(id.into()), at);
        self.aimed = Some(Aimed { item: id.into(), name: name.clone(), at });
    }

    pub fn picked_file(&self) -> Option<String> {
        let mut items = self.page.layout.items.iter().filter(|item| self.picked.items.contains(&item.id));
        let item = items.next().filter(|item| !matches!(item.kind, Kind::Text | Kind::Ink))?;
        items.next().is_none().then(|| item.src.clone())
    }

    pub fn can_switch(&self) -> bool {
        self.aimed.as_ref().is_some_and(|aimed| is_shown(&aimed.name))
    }

    pub(super) fn run_file(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let aimed = self.aimed.take();
        let Some(name) = aimed.as_ref().map(|aimed| aimed.name.clone()).or_else(|| self.picked_file()) else { return id.starts_with("file.") };
        match (id, aimed) {
            ("file.open", _) => self.open_file(&name, cx),
            ("file.reveal", _) => cx.reveal_path(&self.file(&name, cx)),
            ("file.switch", Some(aimed)) => {
                self.alter_line(&aimed, cx, |line| line.strip_prefix('!').map_or_else(|| format!("!{line}"), str::to_string))
            }
            ("file.remove", Some(aimed)) => self.alter_line(&aimed, cx, |_| String::new()),
            _ => return id.starts_with("file."),
        }
        true
    }

    fn alter_line(&mut self, aimed: &Aimed, cx: &mut Context<Self>, change: impl FnOnce(&str) -> String) {
        self.start(Place::Item(aimed.item.clone()), aimed.at, cx);
        self.alter(false, cx, |buffer| {
            let line = buffer.line(aimed.at);
            let old = buffer.text[line.clone()].to_string();
            let front = old.len() - old.trim_start().len();
            let new = format!("{}{}", &old[..front], change(old.trim_start()));
            buffer.replace(line, &new);
        });
        self.finish(cx);
    }
}
