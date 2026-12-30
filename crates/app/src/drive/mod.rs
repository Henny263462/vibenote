mod live;
mod share;

use crate::book::book;
use crate::bring::From;
use crate::pointer::{Finger, Phase, Sample};
use crate::ui::window::Main;
use gpui::{
    AnyWindowHandle, App, AsyncApp, Entity, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput,
    Point, ScrollDelta, ScrollEvent, Window, point, px,
};
use live::letter;
use serde::Deserialize;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    Key(String),
    Type(String),
    Click([f32; 2]),
    Double([f32; 2]),
    Right([f32; 2]),
    Hover([f32; 2]),
    Drag(Vec<[f32; 2]>),
    Hold(Vec<[f32; 2]>),
    Lift([f32; 2]),
    Pen(Vec<[f32; 3]>),
    Touch(Vec<(String, u32, f32, f32)>),
    Scroll([f32; 4]),
    Zoom([f32; 3]),
    Files(Vec<String>),
    Cells(String),
    Run(String),
    Obsidian(String),
    OneNote(Vec<String>),
    Open(String),
    Shot(String),
    Desk(Option<[f32; 2]>, String),
    Roll(f32),
    Wait(u64),
    Bench(usize),
    Pdf(String),
    Share(Vec<String>),
    Write(String),
    Tap(String),
    Slowly(String),
    Sketch(Vec<[f32; 3]>),
    Peek(String),
    Mark(String),
    Await(String),
}

fn at(spot: [f32; 2]) -> Point<Pixels> {
    point(px(spot[0]), px(spot[1]))
}

fn send(input: PlatformInput, window: &mut Window, cx: &mut App) {
    window.dispatch_event(input, cx);
}

fn go(spot: [f32; 2], pressed: bool, window: &mut Window, cx: &mut App) {
    let button = pressed.then_some(MouseButton::Left);
    send(PlatformInput::MouseMove(MouseMoveEvent { position: at(spot), pressed_button: button, modifiers: Modifiers::default() }), window, cx);
}

fn press(spot: [f32; 2], button: MouseButton, count: usize, window: &mut Window, cx: &mut App) {
    let event = MouseDownEvent { button, position: at(spot), modifiers: Modifiers::default(), click_count: count, first_mouse: false };
    send(PlatformInput::MouseDown(event), window, cx);
}

fn lift(spot: [f32; 2], button: MouseButton, count: usize, window: &mut Window, cx: &mut App) {
    send(PlatformInput::MouseUp(MouseUpEvent { button, position: at(spot), modifiers: Modifiers::default(), click_count: count }), window, cx);
}

fn draw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

pub fn start(handle: AnyWindowHandle, main: Entity<Main>, cx: &mut App) {
    let Some(path) = std::env::var_os("VIBENOTE_DRIVE") else { return };
    let steps: Vec<Step> =
        std::fs::read(path).map_err(anyhow::Error::from).and_then(|text| Ok(serde_json::from_slice(&text)?)).expect("drive script");
    cx.spawn(async move |cx: &mut AsyncApp| {
        for step in steps {
            let pause = match &step {
                Step::Wait(time) => *time,
                _ => 0,
            };
            if let Step::Await(path) = &step {
                for _ in 0..800 {
                    if std::path::Path::new(path).exists() {
                        break;
                    }
                    cx.background_executor().timer(Duration::from_millis(50)).await;
                }
            }
            for (step, pause) in spread(step) {
                let done = handle.update(cx, |_, window, cx| run(step, &main, window, cx));
                if let Err(error) = done {
                    eprintln!("{error:#}");
                }
                cx.background_executor().timer(Duration::from_millis(pause)).await;
            }
            cx.background_executor().timer(Duration::from_millis(pause.max(8))).await;
        }
        let _ = handle.update(cx, |_, window, cx| main.update(cx, |main, cx| main.leave_all(window, cx)));
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn spread(step: Step) -> Vec<(Step, u64)> {
    match step {
        Step::Slowly(text) => text.chars().map(|letter| (Step::Type(letter.into()), 45)).collect(),
        Step::Sketch(points) => (0..points.len()).map(|index| (Step::Sketch(points[..=index].to_vec()), 25)).collect(),
        step => vec![(step, 0)],
    }
}

fn run(step: Step, main: &Entity<Main>, window: &mut Window, cx: &mut App) {
    draw(window, cx);
    match step {
        Step::Key(keys) => {
            for part in keys.leak().split(' ') {
                window.dispatch_keystroke(Keystroke::parse(part).expect("keys"), cx);
                draw(window, cx);
            }
        }
        Step::Type(text) => {
            for letter in text.chars() {
                let key = if letter == '\n' { "enter".to_string() } else { letter.to_lowercase().to_string() };
                let char = (letter != '\n').then(|| letter.to_string());
                window.dispatch_keystroke(
                    Keystroke { modifiers: Modifiers::default(), key: if letter == ' ' { "space".into() } else { key }, key_char: char },
                    cx,
                );
                draw(window, cx);
            }
        }
        Step::Click(spot) | Step::Double(spot) | Step::Right(spot) if matches!(step, Step::Click(_) | Step::Double(_) | Step::Right(_)) => {
            let button = if matches!(step, Step::Right(_)) { MouseButton::Right } else { MouseButton::Left };
            for count in 1..=if matches!(step, Step::Double(_)) { 2 } else { 1 } {
                go(spot, false, window, cx);
                draw(window, cx);
                press(spot, button, count, window, cx);
                draw(window, cx);
                lift(spot, button, count, window, cx);
                draw(window, cx);
            }
        }
        Step::Click(_) | Step::Double(_) | Step::Right(_) => {}
        Step::Slowly(_) => {}
        Step::Sketch(points) => live::sketch(&points, main, cx),
        Step::Peek(name) => live::peek(&name, main, cx),
        Step::Hover(spot) => go(spot, false, window, cx),
        Step::Hold(spots) => {
            press(spots[0], MouseButton::Left, 1, window, cx);
            for spot in spots {
                go(spot, true, window, cx);
                draw(window, cx);
            }
        }
        Step::Lift(spot) => lift(spot, MouseButton::Left, 1, window, cx),
        Step::Drag(spots) => {
            let (first, last) = (spots[0], spots[spots.len() - 1]);
            go(first, false, window, cx);
            draw(window, cx);
            press(first, MouseButton::Left, 1, window, cx);
            for spot in spots {
                go(spot, true, window, cx);
                draw(window, cx);
            }
            lift(last, MouseButton::Left, 1, window, cx);
        }
        Step::Pen(points) => {
            let Some(board) = main.read(cx).board() else { return };
            let count = points.len();
            for (index, spot) in points.into_iter().enumerate() {
                let phase = if index == 0 {
                    Phase::Down
                } else if index + 1 == count {
                    Phase::Up
                } else {
                    Phase::Move
                };
                let sample = Sample { phase, at: at([spot[0], spot[1]]), press: spot[2], eraser: false, barrel: false };
                board.update(cx, |board, cx| board.pen(sample, cx));
            }
        }
        Step::Touch(fingers) => {
            let Some(board) = main.read(cx).board() else { return };
            for (phase, id, x, y) in fingers {
                let phase = match phase.as_str() {
                    "down" => Phase::Down,
                    "up" => Phase::Up,
                    _ => Phase::Move,
                };
                board.update(cx, |board, cx| board.finger(Finger { phase, id, at: at([x, y]) }, window, cx));
                draw(window, cx);
            }
        }
        Step::Scroll([x, y, right, down]) => scroll([x, y], [-right, -down], false, window, cx),
        Step::Zoom([x, y, by]) => scroll([x, y], [0., by], true, window, cx),
        Step::Run(id) => {
            let id = crate::commands::find(&id).expect("command").id;
            main.update(cx, |main, cx| main.act(id, window, cx));
        }
        Step::Cells(text) => {
            if let Some(board) = main.read(cx).board() {
                board.update(cx, |board, cx| _ = board.paste_cells(&text, cx));
            }
        }
        Step::Files(paths) => {
            if let Some(board) = main.read(cx).board() {
                board.update(cx, |board, cx| board.add_files(paths.into_iter().map(Into::into).collect(), None, cx));
            }
        }
        Step::Obsidian(path) => book(cx).update(cx, |book, cx| book.bring(From::Obsidian(path.into()), cx)),
        Step::OneNote(paths) => book(cx).update(cx, |book, cx| book.bring(From::OneNote(paths.into_iter().map(Into::into).collect()), cx)),
        Step::Open(path) => drop(main.update(cx, |main, cx| main.open(&path, false, window, cx))),
        Step::Shot(path) => match window.render_to_image() {
            Ok(image) => image.save(path).expect("shot"),
            Err(error) => eprintln!("shot: {error:#}"),
        },
        Step::Wait(_) | Step::Await(_) => {}
        Step::Mark(path) => std::fs::write(path, "").expect("mark"),
        Step::Share(parts) => share::share(parts, cx),
        Step::Write(text) => live::strike(text.chars().map(letter), main, cx),
        Step::Tap(keys) => live::strike(keys.leak().split(' ').map(|key| Keystroke::parse(key).expect("keys")), main, cx),
        Step::Desk(spot, path) => {
            let Some(handle) = main.read(cx).desk_window() else { return eprintln!("no settings window") };
            let _ = handle.update(cx, |_, window, cx| {
                draw(window, cx);
                if let Some(spot) = spot {
                    go(spot, false, window, cx);
                    draw(window, cx);
                    press(spot, MouseButton::Left, 1, window, cx);
                    lift(spot, MouseButton::Left, 1, window, cx);
                    draw(window, cx);
                }
                if !path.is_empty() {
                    window.render_to_image().expect("image").save(path).expect("shot");
                }
            });
        }
        Step::Roll(by) => {
            let Some(handle) = main.read(cx).desk_window() else { return };
            let _ = handle.update(cx, |_, window, cx| {
                scroll([600., 400.], [0., -by], false, window, cx);
                draw(window, cx);
            });
        }
        Step::Pdf(path) => {
            let view = main.read(cx).over.as_ref().and_then(|over| over.0.clone().downcast::<crate::ui::press::Press>().ok());
            view.expect("print dialog").update(cx, |press, cx| press.save(path.into(), cx));
        }
        Step::Bench(count) => {
            let start = Instant::now();
            for index in 0..count {
                scroll([700., 400.], [0., if index % 2 == 0 { -3. } else { 3. }], false, window, cx);
                draw(window, cx);
            }
            println!("bench {:.2} ms", start.elapsed().as_secs_f64() * 1000. / count as f64);
        }
    }
    draw(window, cx);
}

fn scroll(spot: [f32; 2], by: [f32; 2], control: bool, window: &mut Window, cx: &mut App) {
    go(spot, false, window, cx);
    let event = ScrollEvent {
        position: at(spot),
        delta: ScrollDelta::Pixels(at(by)),
        modifiers: Modifiers { control, ..Modifiers::default() },
        ..ScrollEvent::default()
    };
    send(PlatformInput::Scroll(event), window, cx);
}
