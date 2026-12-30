use super::Cloud;
use crate::book::book;
use gpui::Context;
use vibenote_lang::t;
use vibesync::Role;

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub nth: usize,
}

impl Cloud {
    pub fn person(&self, space: &str, user: i64) -> Person {
        let all = self.people.get(space);
        let found = all.and_then(|all| all.iter().enumerate().find(|(_, (id, _))| *id == user));
        match found {
            Some((nth, (_, name))) => Person { name: name.clone(), nth },
            None => Person { name: t("Somebody").into(), nth: user.unsigned_abs() as usize },
        }
    }

    pub fn meet(&mut self, user: i64, cx: &mut Context<Self>) {
        let Some(space) = self.here(cx).filter(|_| self.asking.is_none()) else { return };
        if self.people.get(&space).is_some_and(|all| all.iter().any(|(id, _)| *id == user)) {
            return;
        }
        let own = space.clone();
        let asked = self.ask(cx, move |sync| async move { sync.members(&own).await });
        self.asking = Some(cx.spawn(async move |this, cx| {
            let found = asked.await;
            if found.is_err() {
                cx.background_executor().timer(std::time::Duration::from_secs(10)).await;
            }
            let _ = this.update(cx, |cloud, cx| {
                cloud.asking = None;
                let Ok(members) = found else { return };
                let mut all: Vec<_> = members.into_iter().map(|member| (member.id, member.name)).collect();
                all.sort_unstable();
                cloud.people.insert(space, all);
                cx.notify();
            });
        }));
    }

    pub(super) fn bar(&self, cx: &mut Context<Self>) {
        let share = book(cx).read(cx).vault.as_ref().and_then(|vault| self.share_at(&vault.root, cx)).filter(|share| share.on);
        let barred = share.and_then(|share| self.place(&share.space)).is_some_and(|place| place.accepted && place.role == Role::Viewer);
        if book(cx).read(cx).barred != barred {
            book(cx).update(cx, |book, cx| {
                book.barred = barred;
                cx.notify();
            });
        }
    }
}
