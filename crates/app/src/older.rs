use crate::book::{Book, Told};
use gpui::Context;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use vibenote_core::vault::{Renewed, Vault, title};
use vibenote_lang::{many, tf};

const NAMED: usize = 3;

impl Book {
    pub fn take(&mut self, vault: Vault, cx: &mut Context<Self>) {
        let root = vault.root.clone();
        if self.renewing.contains(&root) {
            self.opening = Some(root);
            return cx.notify();
        }
        let all = vault.old_pages(&vault.tree()).len();
        if all == 0 {
            return self.enter(vault, cx);
        }
        let count = Arc::<AtomicUsize>::default();
        self.renewing.push(root.clone());
        self.progress = Some((count.clone(), all));
        self.opening = Some(root.clone());
        cx.notify();
        let work = cx.background_executor().spawn(async move { (vault.renew(&count), vault) });
        cx.spawn(async move |this, cx| {
            let (done, vault) = work.await;
            let _ = this.update(cx, |book, cx| {
                book.renewing.retain(|other| *other != root);
                if let Ok(done) = &done {
                    book.saved.desks.entry(root.clone()).or_default().moved(&done.moved);
                }
                if book.opening.as_ref() == Some(&root) {
                    book.enter(vault, cx);
                    book.tell(&root, done, cx);
                } else {
                    book.keep(cx);
                }
            });
        })
        .detach();
    }

    fn tell(&mut self, root: &Path, done: anyhow::Result<Renewed>, cx: &mut Context<Self>) {
        let done = match done {
            Ok(done) => done,
            Err(error) => return self.fail(&error, cx),
        };
        let desk = self.saved.desks.entry(root.into()).or_default();
        let known = desk.kept == done.kept;
        desk.kept = done.kept;
        if !known && !desk.kept.is_empty() {
            let mut names: Vec<&str> = desk.kept.iter().take(NAMED).map(|path| title(path)).collect();
            if desk.kept.len() > NAMED {
                names.push("…");
            }
            cx.emit(Told::Problem(tf("These old pages could not be turned into Markdown files and stay as they are: {}", &[&names.join(", ")])));
        } else if !done.moved.is_empty() {
            cx.emit(Told::Note(many(done.moved.len(), "1 old page is a Markdown file now", "{} old pages are Markdown files now")));
        }
        self.keep(cx);
    }
}
