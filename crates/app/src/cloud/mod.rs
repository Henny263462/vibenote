mod cards;
mod faults;
mod folders;
mod persons;
mod spaces;

pub use faults::told;
pub use folders::Health;
pub use persons::Person;

use crate::book::{Book, Told, book};
use crate::saved::folder;
use folders::Link;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global, Subscription, Task};
use std::collections::{BTreeMap, BTreeSet};
use vibesync::{Event, Setup, State, Sync, Trouble};
use vibesync_folder::Note;

pub const NOTEBOOK: &str = "vibenote/notebook";
pub const OWN: &str = "vibenote/own";

pub struct Cloud {
    pub sync: Option<Sync>,
    pub broken: Option<String>,
    links: BTreeMap<String, Link>,
    resting: BTreeSet<String>,
    skipped: BTreeMap<(String, String), String>,
    troubles: BTreeMap<String, Trouble>,
    people: BTreeMap<String, Vec<(i64, String)>>,
    asking: Option<Task<()>>,
    making: bool,
    tell: UnboundedSender<(String, Note)>,
    _tasks: Vec<Task<()>>,
    _watch: Subscription,
}

pub struct Heard(pub Event);

struct Shelf(Entity<Cloud>);

impl Global for Shelf {}

impl EventEmitter<Heard> for Cloud {}

pub fn cloud(cx: &App) -> Entity<Cloud> {
    cx.global::<Shelf>().0.clone()
}

fn setup() -> Setup {
    let mut setup = Setup::new("vibenote", folder().join("sync"));
    if std::env::var_os("VIBENOTE_HOME").is_some() {
        setup.vault = folder().join("sync").join("account.bin");
    }
    setup
}

impl Cloud {
    pub fn install(cx: &mut App) {
        let shelf = cx.new(Self::new);
        cx.set_global(Shelf(shelf.clone()));
        shelf.update(cx, |cloud, cx| cloud.tend(cx));
    }

    fn new(cx: &mut Context<Self>) -> Self {
        let (tell, mut notes) = unbounded::<(String, Note)>();
        let mut tasks = vec![cx.spawn(async move |this, cx| {
            while let Some((space, note)) = notes.next().await {
                if this.update(cx, |cloud: &mut Self, cx| cloud.noted(&space, note, cx)).is_err() {
                    return;
                }
            }
        })];
        let (sync, broken) = match Sync::open(setup()) {
            Ok((sync, mut events)) => {
                tasks.push(cx.spawn(async move |this, cx| {
                    while let Some(event) = events.recv().await {
                        if this.update(cx, |cloud: &mut Self, cx| cloud.heard(event, cx)).is_err() {
                            return;
                        }
                    }
                }));
                (Some(sync), None)
            }
            Err(error) => (None, Some(told(&error))),
        };
        Self {
            sync,
            broken,
            links: BTreeMap::new(),
            resting: BTreeSet::new(),
            skipped: BTreeMap::new(),
            troubles: BTreeMap::new(),
            people: BTreeMap::new(),
            asking: None,
            making: false,
            tell,
            _tasks: tasks,
            _watch: cx.subscribe(&book(cx), Self::booked),
        }
    }

    pub fn state(&self) -> State {
        self.sync.as_ref().map_or(State::SignedOut, Sync::state)
    }

    fn heard(&mut self, event: Event, cx: &mut Context<Self>) {
        for link in self.links.values() {
            link.mirror.hear(&event);
        }
        match &event {
            Event::State(State::Working) => self.troubles.clear(),
            Event::Account => {
                self.people.clear();
                self.tend(cx);
            }
            Event::Spaces => self.tend(cx),
            Event::Trouble { space, what } => drop(self.troubles.insert(space.clone(), *what)),
            _ => {}
        }
        cx.emit(Heard(event));
        cx.notify();
    }

    fn booked(&mut self, _: Entity<Book>, told: &Told, cx: &mut Context<Self>) {
        match told {
            Told::Opened => self.tend(cx),
            Told::Touched(_) => {
                if let Some(link) = self.here(cx).and_then(|space| self.links.get(&space)) {
                    link.mirror.nudge();
                }
                self.rename(cx);
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn shut(&self) {
        if let Some(sync) = &self.sync {
            let _ = sync.save();
        }
    }
}
