use super::{Cloud, faults};
use crate::book::{Book, Told, book};
use crate::saved::Share;
use gpui::{AppContext, Context};
use std::path::{Path, PathBuf};
use vibenote_core::page::history;
use vibenote_core::vault::Vault;
use vibenote_lang::{t, tf};
use vibesync::{Doc, State};
use vibesync_folder::{Mirror, Note, Options};

pub struct Link {
    pub root: PathBuf,
    pub mirror: Mirror,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Health {
    Off,
    Out,
    Offline,
    Busy,
    Fresh,
    Bad(String),
}

impl Health {
    pub fn sign(&self) -> &'static str {
        match self {
            Self::Off | Self::Out | Self::Offline => "cloud-off",
            Self::Busy => "sync",
            Self::Fresh => "cloud",
            Self::Bad(_) => "warn",
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Off => t("Not synced").into(),
            Self::Out => t("Signed out, not synced").into(),
            Self::Offline => t("Offline, changes are sent later").into(),
            Self::Busy => t("Syncing …").into(),
            Self::Fresh => t("Up to date").into(),
            Self::Bad(text) => text.clone(),
        }
    }
}

impl Book {
    pub fn follow(&mut self, moved: Vec<(String, String)>, cx: &mut Context<Self>) {
        if let Some(vault) = self.vault.clone() {
            moved.iter().for_each(|(from, to)| history::rename(&vault, from, to));
        }
        self.saved.desk().moved(&moved);
        self.keep(cx);
        cx.emit(Told::Moved(moved));
        self.read(cx);
    }
}

impl Cloud {
    pub fn share_at(&self, root: &Path, cx: &gpui::App) -> Option<Share> {
        book(cx).read(cx).saved.shares.get(root).cloned()
    }

    pub fn here(&self, cx: &gpui::App) -> Option<String> {
        let shelf = book(cx).read(cx);
        let root = &shelf.vault.as_ref()?.root;
        self.links.iter().find(|(_, link)| link.root == *root).map(|(space, _)| space.clone())
    }

    pub fn page(&self, space: &str, path: &str) -> Option<Doc> {
        self.links.get(space)?.mirror.page(path)
    }

    pub fn path(&self, space: &str, doc: &str, cx: &gpui::App) -> Option<String> {
        let path = self.links.get(space)?.mirror.path(doc)?;
        book(cx).read(cx).tree.pages().into_iter().map(|page| &page.path).find(|own| own.to_lowercase() == path).cloned()
    }

    pub fn nudge(&self, space: &str) {
        if let Some(link) = self.links.get(space) {
            link.mirror.nudge();
        }
    }

    pub fn edited(&self, space: &str, doc: &Doc) {
        if let Some(link) = self.links.get(space) {
            link.mirror.edited(doc);
        }
    }

    pub fn health(&self, root: &Path, cx: &gpui::App) -> Health {
        let shares = &book(cx).read(cx).saved.shares;
        let Some(share) = shares.get(root).filter(|share| share.on) else { return Health::Off };
        let Some(sync) = self.sync.as_ref().filter(|sync| sync.me().is_some()) else { return Health::Out };
        if !self.links.contains_key(&share.space) {
            let known = sync.spaces().iter().any(|place| place.id == share.space);
            return match self.state() {
                State::Offline if !known => Health::Offline,
                State::Live if !known => Health::Bad(t("This notebook is not on the server or belongs to another account.").into()),
                _ => Health::Busy,
            };
        }
        if let Some(what) = self.troubles.get(&share.space) {
            return Health::Bad(faults::trouble(*what).into());
        }
        match self.state() {
            State::Offline | State::SignedOut => Health::Offline,
            State::Live if sync.is_caught_up(&share.space) => Health::Fresh,
            _ => Health::Busy,
        }
    }

    pub fn skipped(&self, space: &str) -> Vec<(String, String)> {
        let own = self.skipped.iter().filter(|((other, _), _)| other == space);
        own.map(|((_, path), text)| (path.clone(), text.clone())).collect()
    }

    pub fn tend(&mut self, cx: &mut Context<Self>) {
        self.bar(cx);
        let shares = book(cx).read(cx).saved.shares.clone();
        let spaces = self.sync.as_ref().map(|sync| sync.spaces()).unwrap_or_default();
        let wanted = |root: &Path, space: &str| {
            let on = shares.get(root).is_some_and(|share| share.on && share.space == space);
            on && root.is_dir() && spaces.iter().any(|place| place.id == space && place.accepted)
        };
        let old: Vec<String> = self.links.iter().filter(|(space, link)| !wanted(&link.root, space)).map(|(space, _)| space.clone()).collect();
        for space in old {
            let Some(link) = self.links.remove(&space) else { continue };
            self.resting.insert(space.clone());
            let ended = cx.background_spawn(async move { link.mirror.stop() });
            cx.spawn(async move |this, cx| {
                ended.await;
                let _ = this.update(cx, |cloud, cx| {
                    cloud.resting.remove(&space);
                    cloud.tend(cx);
                });
            })
            .detach();
        }
        for (root, share) in shares.iter().filter(|(root, share)| wanted(root, &share.space)) {
            if !self.links.contains_key(&share.space) && !self.resting.contains(&share.space) {
                self.link(root, &share.space);
            }
        }
        cx.notify();
    }

    fn link(&mut self, root: &Path, space: &str) {
        let Some(sync) = self.sync.clone() else { return };
        let vault = Vault { root: root.to_path_buf() };
        let mut options = Options::new(space, root, vault.private("sync.bin"));
        options.conflict = t("conflict").into();
        options.remove = Box::new(move |path| vault.lose(path).map_err(std::io::Error::other));
        let (tell, own) = (self.tell.clone(), space.to_string());
        let started = Mirror::start(sync, options, move |note| drop(tell.unbounded_send((own.clone(), note))));
        match started {
            Ok(mirror) => drop(self.links.insert(space.into(), Link { root: root.into(), mirror })),
            Err(error) => self.broken = Some(error.to_string()),
        }
    }

    pub(super) fn noted(&mut self, space: &str, note: Note, cx: &mut Context<Self>) {
        let is_open = self.here(cx).as_deref() == Some(space);
        match note {
            Note::Written(path) => drop(self.skipped.remove(&(space.into(), path))),
            Note::Skipped { path, why } => drop(self.skipped.insert((space.into(), path), faults::why(why).into())),
            Note::Moved { from, to } if is_open => book(cx).update(cx, |book, cx| book.follow(vec![(from, to)], cx)),
            Note::Removed(path) if is_open => book(cx).update(cx, |book, cx| {
                cx.emit(Told::Gone(path));
                book.read(cx);
            }),
            Note::Conflict { path, copy } if is_open => {
                let text = tf("“{}” was changed in two places. The other version is in “{}”.", &[&path, &copy]);
                book(cx).update(cx, |_, cx| cx.emit(Told::Note(text)));
            }
            Note::Emptied if is_open => {
                let text = t("The folder of this notebook is suddenly empty. The sync waits and deletes nothing.");
                book(cx).update(cx, |_, cx| cx.emit(Told::Problem(text.into())));
            }
            _ => {}
        }
        cx.notify();
    }
}
