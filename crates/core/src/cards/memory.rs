use super::{Card, key};
use crate::files::{read_json, write_json};
use crate::model::PRIVATE;
use crate::vault::Vault;
use anyhow::Result;
use chrono::{DateTime, Utc};
use jiff::{Timestamp, Zoned};
use rs_fsrs::{FSRS, Parameters, Rating, Seed, State};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

const FILE: &str = "cards.json";
const RATINGS: [Rating; 4] = [Rating::Again, Rating::Hard, Rating::Good, Rating::Easy];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub due: Timestamp,
    pub last: Timestamp,
    pub stability: f64,
    pub difficulty: f64,
    pub days: i64,
    pub reps: i32,
    pub lapses: i32,
    pub state: u8,
    pub front: String,
    pub back: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standing {
    New,
    Due,
    Later,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub day: String,
    pub fresh: usize,
    pub cards: BTreeMap<String, Trace>,
}

fn into(when: Timestamp) -> DateTime<Utc> {
    DateTime::from_timestamp(when.as_second(), 0).unwrap_or_default()
}

fn back(when: DateTime<Utc>) -> Timestamp {
    Timestamp::from_second(when.timestamp()).unwrap_or_default()
}

impl Trace {
    fn card(&self) -> rs_fsrs::Card {
        rs_fsrs::Card {
            due: into(self.due),
            stability: self.stability,
            difficulty: self.difficulty,
            elapsed_days: 0,
            scheduled_days: self.days,
            reps: self.reps,
            lapses: self.lapses,
            state: [State::New, State::Learning, State::Review, State::Relearning][usize::from(self.state.min(3))],
            last_review: into(self.last),
        }
    }

    pub fn is_short(&self) -> bool {
        self.state != 2
    }
}

impl Memory {
    fn place(vault: &Vault) -> PathBuf {
        vault.root.join(PRIVATE).join(FILE)
    }

    pub fn load(vault: &Vault) -> Self {
        read_json(&Self::place(vault)).unwrap_or_default()
    }

    pub fn save(&self, vault: &Vault) -> Result<()> {
        write_json(&Self::place(vault), self)
    }

    pub fn join(&mut self, other: Self) {
        for (id, trace) in other.cards {
            if self.cards.get(&id).is_none_or(|own| own.last < trace.last) {
                self.cards.insert(id, trace);
            }
        }
        match self.day.cmp(&other.day) {
            std::cmp::Ordering::Less => (self.day, self.fresh) = (other.day, other.fresh),
            std::cmp::Ordering::Equal => self.fresh = self.fresh.max(other.fresh),
            std::cmp::Ordering::Greater => {}
        }
    }

    pub fn adopt<'a>(&mut self, cards: impl Iterator<Item = &'a Card> + Clone) {
        let live: HashSet<&str> = cards.clone().map(|card| card.id.as_str()).collect();
        let mut lost: Vec<(String, String, String)> = self
            .cards
            .iter()
            .filter(|(id, _)| !live.contains(id.as_str()))
            .map(|(id, trace)| (id.clone(), trace.front.clone(), trace.back.clone()))
            .collect();
        for card in cards {
            if lost.is_empty() || self.cards.contains_key(&card.id) {
                continue;
            }
            let (front, back) = (key(&card.front), key(&card.back));
            let Some(at) = lost.iter().position(|(_, old, _)| *old == front).or_else(|| lost.iter().position(|(_, _, old)| *old == back)) else {
                continue;
            };
            if let Some(trace) = self.cards.remove(&lost.remove(at).0) {
                self.cards.insert(card.id.clone(), Trace { front, back, ..trace });
            }
        }
    }

    pub fn standing(&self, id: &str, now: &Zoned) -> Standing {
        match self.cards.get(id) {
            None => Standing::New,
            Some(trace) if trace.is_short() && trace.due <= now.timestamp() => Standing::Due,
            Some(trace) if !trace.is_short() && trace.due.to_zoned(now.time_zone().clone()).date() <= now.date() => Standing::Due,
            Some(_) => Standing::Later,
        }
    }

    pub fn left(&self, most: usize, now: &Zoned) -> usize {
        if self.day == now.date().to_string() { most.saturating_sub(self.fresh) } else { most }
    }

    pub fn choices(&self, card: &Card, now: &Zoned) -> [Trace; 4] {
        let old = self.cards.get(&card.id);
        let from =
            old.map_or_else(|| rs_fsrs::Card { due: into(now.timestamp()), last_review: into(now.timestamp()), ..Default::default() }, Trace::card);
        let seed = Seed::new(format!("{}{}", card.id, from.reps));
        let plan = FSRS::new(Parameters { enable_fuzz: true, seed, ..Parameters::default() });
        let found = plan.repeat(from, into(now.timestamp()));
        RATINGS.map(|rating| {
            let next = &found[&rating].card;
            Trace {
                due: back(next.due),
                last: now.timestamp(),
                stability: next.stability,
                difficulty: next.difficulty,
                days: next.scheduled_days,
                reps: next.reps,
                lapses: next.lapses,
                state: next.state as u8,
                front: key(&card.front),
                back: key(&card.back),
            }
        })
    }

    pub fn rate(&mut self, card: &Card, choice: usize, now: &Zoned) -> Trace {
        let trace = self.choices(card, now)[choice.min(3)].clone();
        if self.cards.insert(card.id.clone(), trace.clone()).is_none() {
            let today = now.date().to_string();
            self.fresh = if self.day == today { self.fresh + 1 } else { 1 };
            self.day = today;
        }
        trace
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_answer_counts() {
        let card = |id: &str| Card { id: id.into(), src: String::new(), offset: 0, head: String::new(), front: id.into(), back: "x".into() };
        let early: Zoned = "2026-12-29T10:00:00[UTC]".parse().unwrap();
        let late: Zoned = "2026-12-30T10:00:00[UTC]".parse().unwrap();
        let (mut one, mut two) = (Memory::default(), Memory::default());
        one.rate(&card("a"), 2, &early);
        let newest = two.rate(&card("a"), 0, &late);
        let other = one.rate(&card("b"), 2, &early);
        one.join(two.clone());
        two.join(one.clone());
        assert_eq!(one, two);
        assert_eq!((&one.cards["a"], &one.cards["b"], one.day.as_str(), one.fresh), (&newest, &other, "2026-12-30", 1));
    }
}
