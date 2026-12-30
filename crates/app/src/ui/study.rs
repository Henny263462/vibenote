use super::Ask;
use super::learn::{Learn, Round};
use super::widgets::{icon, main_button, quiet_button, small_icon, split, tip};
use crate::theme::Colors;
use gpui::{Context, Div, FontWeight, Stateful, Window, div, prelude::*, px, relative};
use vibenote_core::cards::Trace;
use vibenote_lang::{many, t, tf};

pub const WIDE: f32 = 760.;
pub const HIGH: f32 = 580.;
const ROOM: f32 = WIDE - 96.;
const SOON: i64 = 20 * 60;
const NAMES: [&str; 4] = ["Again", "Hard", "Good", "Easy"];

fn span(trace: &Trace) -> String {
    let minutes = (trace.due.as_second() - trace.last.as_second()) / 60;
    match minutes {
        ..1 => t("now").into(),
        1..60 => tf("{} min", &[&minutes]),
        60..1440 => tf("{} h", &[&(minutes / 60)]),
        _ => match trace.days {
            days @ ..31 => many(days as usize, "1 day", "{} days"),
            days @ 31..365 => many((days as f64 / 30.4).round() as usize, "1 month", "{} months"),
            days => many((days as f64 / 365.).round() as usize, "1 year", "{} years"),
        },
    }
}

fn reach(learn: &mut Learn) -> &mut super::passage::Passage {
    &mut learn.passage
}

impl Round {
    fn next(&mut self, memory: &vibenote_core::cards::Memory) {
        let now = vibenote_core::now().timestamp();
        let due = |card: &(String, vibenote_core::cards::Card)| memory.cards.get(&card.1.id).map(|trace| trace.due);
        self.again.sort_by_key(due);
        let ripe = self.again.first().is_some_and(|card| due(card).is_none_or(|due| due <= now));
        self.now = if ripe || self.waiting.is_empty() { (!self.again.is_empty()).then(|| self.again.remove(0)) } else { self.waiting.pop() };
        self.turned = false;
    }

    fn left(&self) -> usize {
        self.waiting.len() + self.again.len() + usize::from(self.now.is_some())
    }
}

impl Learn {
    pub(super) fn turn(&mut self, cx: &mut Context<Self>) {
        match &mut self.round {
            Some(round) if round.now.is_none() => self.close_round(cx),
            Some(round) if !round.turned => round.turned = true,
            _ => return self.rate(2, cx),
        }
        cx.notify();
    }

    fn close_round(&mut self, cx: &mut Context<Self>) {
        self.round = None;
        self.count(cx);
        cx.notify();
    }

    pub(super) fn rate(&mut self, choice: usize, cx: &mut Context<Self>) {
        let Some(round) = self.round.as_mut().filter(|round| round.turned) else { return };
        let Some((path, card)) = round.now.take() else { return };
        let old = self.memory.cards.get(&card.id).cloned();
        let trace = self.memory.rate(&card, choice, &vibenote_core::now());
        let again = trace.due.as_second() - trace.last.as_second() <= SOON;
        if again {
            round.again.push((path.clone(), card.clone()));
        }
        round.done += 1;
        round.right += usize::from(choice > 0);
        let changed = card.id.clone();
        round.before.push((path, card, old, choice > 0));
        round.next(&self.memory);
        self.keep(&changed, cx);
        cx.notify();
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(round) = &mut self.round else { return };
        let Some((path, card, old, right)) = round.before.pop() else { return };
        round.again.retain(|(_, other)| other.id != card.id);
        round.waiting.retain(|(_, other)| other.id != card.id);
        round.waiting.extend(round.now.take());
        match old {
            Some(old) => drop(self.memory.cards.insert(card.id.clone(), old)),
            None => {
                self.memory.cards.remove(&card.id);
                self.memory.fresh = self.memory.fresh.saturating_sub(1);
            }
        }
        (round.done, round.right) = (round.done - 1, round.right - usize::from(right));
        let changed = card.id.clone();
        (round.now, round.turned) = (Some((path, card)), true);
        self.keep(&changed, cx);
        cx.notify();
    }

    fn keep(&self, changed: &str, cx: &mut Context<Self>) {
        let Some(vault) = &self.vault else { return };
        crate::cloud::cloud(cx).update(cx, |cloud, cx| cloud.learned(&vault.root, &self.memory, changed, cx));
        let Err(error) = self.memory.save(vault) else { return };
        cx.emit(Ask::Say(tf("What you learned cannot be saved: {}", &[&format!("{error:#}")]), true));
    }

    fn answers(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let Some((_, card)) = self.round.as_ref().and_then(|round| round.now.as_ref()) else { return div() };
        let next = self.memory.choices(card, &vibenote_core::now());
        let colors = [c.danger, c.mid, c.accent, c.mid];
        let buttons = NAMES.iter().zip(next).enumerate().map(|(index, (name, trace))| {
            let hover = c.hover;
            let button: Stateful<Div> = div()
                .id(("rate", index))
                .flex_1()
                .h(px(52.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .border_1()
                .border_color(if index == 2 { c.main } else { c.line })
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .tooltip(tip(t(name), (index + 1).to_string()))
                .child(div().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).text_color(colors[index]).child(t(name)))
                .child(div().text_size(px(11.5)).text_color(c.low).child(span(&trace)));
            button.on_click(cx.listener(move |learn, _, _, cx| learn.rate(index, cx)))
        });
        let buttons: Vec<_> = buttons.collect();
        div().flex().gap(px(10.)).children(buttons)
    }

    fn finish(&self, round: &Round, c: &Colors, cx: &mut Context<Self>) -> Div {
        let text = if round.done == 0 {
            t("Nothing to learn right now").to_string()
        } else {
            tf("{} answers, {} % of them right", &[&round.done, &(round.right * 100 / round.done)])
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(icon("checks", 40., c.accent))
            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(t("Done for now")))
            .child(div().text_color(c.mid).child(text))
            .child(
                div()
                    .pt(px(8.))
                    .flex()
                    .gap(px(8.))
                    .child(quiet_button("back", t("All cards"), c).on_click(cx.listener(|learn, _, _, cx| learn.close_round(cx))))
                    .child(main_button("end", t("Close"), c).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close)))),
            )
    }

    pub(super) fn study(&mut self, c: &Colors, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(round) = &self.round else { return div() };
        let share = round.done as f32 / (round.done + round.left()).max(1) as f32;
        let (title, left, turned, undo) = (round.title.clone(), round.left(), round.turned, !round.before.is_empty());
        let head = div()
            .h(px(50.))
            .px(px(14.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(small_icon("decks", "back", c).tooltip(tip(t("All cards"), "")).on_click(cx.listener(|learn, _, _, cx| learn.close_round(cx))))
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(title))
            .when(left > 0, |head| head.child(div().text_size(px(12.5)).text_color(c.low).child(many(left, "1 card left", "{} cards left"))))
            .when(undo, |head| {
                head.child(small_icon("undo", "undo", c).tooltip(tip(t("Undo"), "Ctrl Z")).on_click(cx.listener(|learn, _, _, cx| learn.undo(cx))))
            })
            .child(small_icon("shut", "x", c).tooltip(tip(t("Close"), "Esc")).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close))));
        let bar = div().h(px(3.)).w_full().flex_none().bg(c.line).child(div().h_full().w(relative(share)).bg(c.main));
        let page = div().flex().flex_col().min_h_0().child(head).child(bar);
        let Some((path, card)) = round.now.clone() else {
            return page.child(self.finish(round, c, cx).flex_1());
        };
        let mut passage = std::mem::take(&mut self.passage);
        let front = passage.draw((&path, &card.front), (ROOM, 1.25), reach, window, cx);
        let back = turned.then(|| passage.draw((&path, &card.back), (ROOM, 1.25), reach, window, cx));
        self.passage = passage;
        let gap = card.front.contains("==[…]==");
        let name = if card.head.is_empty() { t("Go to the page").to_string() } else { card.head.clone() };
        let place = super::widgets::link("place", name, c).on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(Ask::Spot(path.clone(), card.src.clone(), card.offset, false));
        }));
        let sides = div()
            .id("sides")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(48.))
            .py(px(30.))
            .flex()
            .flex_col()
            .gap(px(22.))
            .when(!(gap && turned), |sides| sides.child(front))
            .when(turned && !gap, |sides| sides.child(split(c).w_full().h(px(1.)).mx_0()))
            .children(back);
        let foot = div().px(px(20.)).pb(px(18.)).pt(px(10.)).flex().flex_col().gap(px(12.)).child(div().flex().child(place)).child(if turned {
            self.answers(c, cx).into_any_element()
        } else {
            main_button("turn", t("Show answer"), c)
                .h(px(52.))
                .justify_center()
                .tooltip(tip(t("Show answer"), t("Space")))
                .on_click(cx.listener(|learn, _, _, cx| learn.turn(cx)))
                .into_any_element()
        });
        page.child(sides).child(foot)
    }
}
