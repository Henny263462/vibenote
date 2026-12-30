use super::{Cloud, NOTEBOOK, told};
use crate::book::book;
use crate::saved::Share;
use gpui::{Context, Task};
use std::path::{Path, PathBuf};
use vibenote_core::names::{clean, free};
use vibenote_core::vault::Vault;
use vibesync::{Place, Result, Role, Sync};

impl Cloud {
    pub fn notebooks(&self) -> Vec<Place> {
        let mut all = self.sync.as_ref().map(Sync::spaces).unwrap_or_default();
        all.retain(|place| place.kind == NOTEBOOK);
        all.sort_by_key(|place| place.name.to_lowercase());
        all
    }

    pub fn place(&self, space: &str) -> Option<Place> {
        self.sync.as_ref()?.spaces().into_iter().find(|place| place.id == space)
    }

    pub fn ask<T: 'static, F>(&self, cx: &mut Context<Self>, job: impl FnOnce(Sync) -> F) -> Task<std::result::Result<T, String>>
    where
        F: Future<Output = Result<T>> + 'static,
    {
        let Some(sync) = self.sync.clone() else {
            let text = self.broken.clone().unwrap_or_default();
            return Task::ready(Err(text));
        };
        let work = job(sync);
        cx.spawn(async move |_, _| work.await.map_err(|error| told(&error)))
    }

    pub fn turn_on(&mut self, root: PathBuf, cx: &mut Context<Self>) -> Task<std::result::Result<(), String>> {
        let known = self.share_at(&root, cx).filter(|share| self.place(&share.space).is_some_and(|place| place.accepted));
        if let Some(share) = known {
            self.keep(root, Share { on: true, ..share }, cx);
            return Task::ready(Ok(()));
        }
        let name = Vault { root: root.clone() }.name();
        let made = self.ask(cx, move |sync| async move { sync.make_space(&name, NOTEBOOK).await });
        cx.spawn(async move |this, cx| {
            let space = made.await?;
            let _ = this.update(cx, |cloud, cx| cloud.keep(root, Share { space, on: true }, cx));
            Ok(())
        })
    }

    pub fn turn_off(&mut self, root: &Path, cx: &mut Context<Self>) {
        if let Some(share) = self.share_at(root, cx) {
            self.keep(root.into(), Share { on: false, ..share }, cx);
        }
    }

    pub fn forget(&mut self, space: &str, cx: &mut Context<Self>) {
        book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.shares.retain(|_, share| share.space != space)));
        self.tend(cx);
    }

    fn keep(&mut self, root: PathBuf, share: Share, cx: &mut Context<Self>) {
        book(cx).update(cx, |book, cx| book.set(cx, |saved| drop(saved.shares.insert(root, share))));
        self.tend(cx);
    }

    pub fn load(&mut self, space: &str, home: &Path, cx: &mut Context<Self>) -> std::result::Result<PathBuf, String> {
        let name = self.place(space).map(|place| clean(&place.name)).filter(|name| !name.is_empty()).unwrap_or_else(|| "VibeNote".into());
        let root = home.join(free(home, &name, ""));
        std::fs::create_dir_all(root.join(vibenote_core::model::PRIVATE)).map_err(|error| error.to_string())?;
        self.keep(root.clone(), Share { space: space.into(), on: true }, cx);
        Ok(root)
    }

    pub(super) fn rename(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.here(cx).and_then(|space| self.place(&space)).filter(|place| place.role == Role::Owner) else { return };
        let Some(name) = book(cx).read(cx).vault.as_ref().and_then(|vault| vault.given_name()).filter(|name| *name != place.name) else { return };
        self.ask(cx, move |sync| async move { sync.rename_space(&place.id, &name).await }).detach();
    }

    pub fn copies(&self, space: &str, cx: &gpui::App) -> Vec<PathBuf> {
        let shares = &book(cx).read(cx).saved.shares;
        shares.iter().filter(|(root, share)| share.space == space && root.is_dir()).map(|(root, _)| root.clone()).collect()
    }
}
