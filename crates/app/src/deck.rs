use gpui::{App, AppContext, Context, Entity, EventEmitter, Global, Task};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use vibenote_core::marks::Marks;
use vibenote_lang::{t, tf};
use vibenote_tape::{Fault, Player, Recorder, Source, length};

const BEAT: Duration = Duration::from_millis(50);
const PACES: &[f32] = &[1., 1.25, 1.5, 2., 0.75];

pub struct Tape {
    recorder: Recorder,
    pub file: PathBuf,
    pub page: String,
    pub marks: Marks,
    pub level: f32,
}

pub struct Play {
    player: Player,
    pub file: PathBuf,
    pub pace: f32,
    pub marks: Marks,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Taped { at: f32, level: f32, on: bool },
    Loaded { at: f32, long: f32, on: bool, pace: f32 },
    Waiting,
    Still(Option<f32>),
}

pub enum Heard {
    Problem(String),
    Saved,
}

#[derive(Default)]
pub struct Deck {
    pub tape: Option<Tape>,
    pub play: Option<Play>,
    lengths: HashMap<PathBuf, Option<f32>>,
    waiting: Option<(PathBuf, Task<()>)>,
    closing: Option<PathBuf>,
    beat: Option<Task<()>>,
}

struct Shelf(Entity<Deck>);

impl Global for Shelf {}

impl EventEmitter<Heard> for Deck {}

pub fn deck(cx: &App) -> Entity<Deck> {
    cx.global::<Shelf>().0.clone()
}

pub fn install(cx: &mut App) {
    let entity = cx.new(|_| Deck::default());
    cx.set_global(Shelf(entity));
}

pub fn clock(seconds: f32) -> String {
    let all = seconds.max(0.) as u32;
    let (hours, minutes, rest) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{rest:02}") } else { format!("{minutes}:{rest:02}") }
}

fn told(fault: Fault) -> String {
    match fault {
        Fault::Missing => t("No microphone found.").into(),
        Fault::Blocked => {
            t("Windows blocks the microphone. Allow it for desktop apps in the Windows settings under Privacy & security, Microphone.").into()
        }
        Fault::Other(text) => tf("Recording failed: {}", &[&text]),
    }
}

fn open(file: &Path) -> Result<Recorder, Fault> {
    match std::env::var_os("VIBENOTE_VOICE").filter(|_| cfg!(feature = "drive")) {
        Some(voice) => Recorder::new(Source::File(Path::new(&voice)), file),
        None if cfg!(feature = "drive") => Err(Fault::Missing),
        None => Recorder::new(Source::Mic, file),
    }
}

impl Deck {
    pub fn record(&self, file: PathBuf, page: String, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let target = file.clone();
        let work = cx.background_executor().spawn(async move { open(&target) });
        cx.spawn(async move |this, cx| {
            let mut recorder = work.await.map_err(told)?;
            recorder.go();
            let _ = this.update(cx, |deck, cx| {
                if let Some(play) = &deck.play {
                    play.player.rest();
                }
                deck.tape = Some(Tape { recorder, file, page, marks: Marks::default(), level: 0. });
                deck.tick(cx);
            });
            Ok(())
        })
    }

    pub fn hold(&mut self, cx: &mut Context<Self>) {
        if let Some(tape) = &mut self.tape {
            if tape.recorder.is_on() { tape.recorder.rest() } else { tape.recorder.go() }
        }
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        let Some(tape) = self.tape.take() else { return };
        let file = tape.file.clone();
        let work = cx.background_executor().spawn(async move { close(tape) });
        self.closing = Some(file.clone());
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |deck, cx| {
                deck.closing = None;
                deck.lengths.insert(file, done.as_ref().ok().copied());
                cx.emit(done.map_or_else(Heard::Problem, |_| Heard::Saved));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn shut(&mut self) {
        self.play = None;
        if let Some(tape) = self.tape.take() {
            let _ = close(tape);
        }
    }

    pub fn taped(&mut self, work: impl FnOnce(&mut Marks, f32)) {
        if let Some(tape) = self.tape.as_mut().filter(|tape| tape.recorder.is_on()) {
            let at = tape.recorder.at();
            work(&mut tape.marks, at);
        }
    }

    pub fn play(&mut self, file: &Path, from: Option<f32>, cx: &mut Context<Self>) {
        if let Some(play) = self.play.as_ref().filter(|play| play.file == file) {
            match from {
                Some(from) => {
                    play.player.seek(from);
                    play.player.go();
                }
                None if play.player.is_on() => play.player.rest(),
                None => {
                    if play.player.at() + 0.1 >= play.player.long {
                        play.player.seek(0.);
                    }
                    play.player.go();
                }
            }
            return self.tick(cx);
        }
        let (path, pace) = (file.to_path_buf(), self.play.as_ref().map_or(1., |play| play.pace));
        let target = path.clone();
        let work = cx.background_executor().spawn(async move { (Player::open(&target, cfg!(feature = "drive")), Marks::read(&target)) });
        let task = cx.spawn(async move |this, cx| {
            let (player, marks) = work.await;
            let _ = this.update(cx, |deck, cx| {
                let Some((file, _)) = deck.waiting.take() else { return };
                match player {
                    Ok(player) => {
                        player.pace(pace);
                        if let Some(from) = from {
                            player.seek(from);
                        }
                        player.go();
                        deck.play = Some(Play { player, file, pace, marks });
                        deck.tick(cx);
                    }
                    Err(error) => cx.emit(Heard::Problem(format!("{error:#}"))),
                }
                cx.notify();
            });
        });
        self.play = None;
        self.waiting = Some((path, task));
        cx.notify();
    }

    pub fn seek(&mut self, file: &Path, share: f32, cx: &mut Context<Self>) {
        match self.play.as_ref().filter(|play| play.file == file) {
            Some(play) => play.player.seek(share * play.player.long),
            None => {
                let long = self.lengths.get(file).copied().flatten().unwrap_or(0.);
                self.play(file, Some(share * long), cx);
            }
        }
        cx.notify();
    }

    pub fn faster(&mut self, cx: &mut Context<Self>) {
        if let Some(play) = &mut self.play {
            let now = PACES.iter().position(|pace| *pace == play.pace).unwrap_or(0);
            play.pace = PACES[(now + 1) % PACES.len()];
            play.player.pace(play.pace);
        }
        cx.notify();
    }

    pub fn state(&mut self, file: &Path, cx: &mut Context<Self>) -> State {
        if let Some(tape) = self.tape.as_ref().filter(|tape| tape.file == file) {
            return State::Taped { at: tape.recorder.at(), level: tape.level, on: tape.recorder.is_on() };
        }
        if let Some(play) = self.play.as_ref().filter(|play| play.file == file) {
            return State::Loaded { at: play.player.at(), long: play.player.long, on: play.player.is_on(), pace: play.pace };
        }
        if self.closing.as_deref() == Some(file) || self.waiting.as_ref().is_some_and(|(path, _)| path == file) {
            return State::Waiting;
        }
        if let Some(long) = self.lengths.get(file) {
            return State::Still(*long);
        }
        self.lengths.insert(file.into(), None);
        let (path, target) = (file.to_path_buf(), file.to_path_buf());
        let work = cx.background_executor().spawn(async move { length(&target) });
        cx.spawn(async move |this, cx| {
            let long = work.await;
            let _ = this.update(cx, |deck, cx| {
                deck.lengths.insert(path, long);
                cx.notify();
            });
        })
        .detach();
        State::Still(None)
    }

    pub fn now(&self) -> Option<(&Play, usize)> {
        let play = self.play.as_ref().filter(|play| play.player.is_on())?;
        Some((play, play.marks.at(play.player.at())?))
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.beat = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                let goes = this.update(cx, |deck, cx| {
                    if let Some(tape) = &mut deck.tape {
                        tape.level = (tape.level * 0.8).max(if tape.recorder.is_on() { tape.recorder.level() } else { 0. });
                    }
                    if deck.tape.as_ref().is_some_and(|tape| tape.recorder.is_broken()) {
                        cx.emit(Heard::Problem(t("The microphone is gone. The recording up to here is saved.").into()));
                        deck.stop(cx);
                    }
                    cx.notify();
                    deck.tape.is_some() || deck.play.as_ref().is_some_and(|play| play.player.is_on())
                });
                if !goes.unwrap_or(false) {
                    return;
                }
            }
        }));
    }
}

fn close(tape: Tape) -> Result<f32, String> {
    let Tape { recorder, file, marks, .. } = tape;
    let long = recorder.finish().map_err(told)?;
    marks.write(&file).map_err(|error| format!("{error:#}"))?;
    Ok(long)
}
