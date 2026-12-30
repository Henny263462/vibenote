use super::{Cloud, OWN};
use gpui::Context;
use serde::{Deserialize, Serialize};
use std::path::Path;
use vibenote_core::cards::{Memory, Trace};
use vibesync::{Doc, Role, State};

const CARDS: &str = "cards";
const DAY: &str = "day";

#[derive(Default, Serialize, Deserialize)]
struct Today {
    day: String,
    fresh: usize,
}

fn recall(doc: &Doc) -> Memory {
    let Today { day, fresh } = doc.one(DAY, "now").unwrap_or_default();
    Memory { day, fresh, cards: doc.all::<Trace>(CARDS) }
}

impl Cloud {
    fn own_docs(&self, root: &Path, cx: &gpui::App) -> Vec<Doc> {
        let Some((sync, share)) = self.sync.as_ref().zip(self.share_at(root, cx).filter(|share| share.on)) else { return Vec::new() };
        let mut spaces: Vec<String> =
            sync.spaces().into_iter().filter(|place| place.kind == OWN && place.role == Role::Owner).map(|place| place.id).collect();
        spaces.sort_unstable();
        spaces.iter().filter_map(|space| sync.doc(space, &format!("cards/{}", share.space)).ok()).collect()
    }

    pub fn recall(&self, root: &Path, memory: &mut Memory, cx: &gpui::App) {
        self.own_docs(root, cx).iter().for_each(|doc| memory.join(recall(doc)));
    }

    pub fn learned(&mut self, root: &Path, memory: &Memory, changed: &str, cx: &mut Context<Self>) {
        let docs = self.own_docs(root, cx);
        let Some(doc) = docs.first() else {
            return self.make_own(root, memory, cx);
        };
        let known = recall(doc);
        for (id, trace) in memory.cards.iter().filter(|(id, trace)| {
            let old = known.cards.get(*id);
            old.is_none_or(|old| old.last < trace.last) || *id == changed && old != Some(trace)
        }) {
            let _ = doc.put(CARDS, id, trace);
        }
        if known.cards.contains_key(changed) && !memory.cards.contains_key(changed) {
            let _ = doc.cut(CARDS, changed);
        }
        if known.day <= memory.day && (known.day.as_str(), known.fresh) != (memory.day.as_str(), memory.fresh) {
            let _ = doc.put(DAY, "now", &Today { day: memory.day.clone(), fresh: memory.fresh });
        }
    }

    fn make_own(&mut self, root: &Path, memory: &Memory, cx: &mut Context<Self>) {
        if self.making || self.state() != State::Live || memory.cards.is_empty() || self.share_at(root, cx).is_none_or(|share| !share.on) {
            return;
        }
        self.making = true;
        let made = self.ask(cx, |sync| async move { sync.make_space("VibeNote", OWN).await });
        let (root, memory) = (root.to_path_buf(), memory.clone());
        cx.spawn(async move |this, cx| {
            let done = made.await.is_ok();
            let _ = this.update(cx, |cloud, cx| {
                cloud.making = false;
                if done && !cloud.own_docs(&root, cx).is_empty() {
                    cloud.learned(&root, &memory, "", cx);
                }
            });
        })
        .detach();
    }
}
