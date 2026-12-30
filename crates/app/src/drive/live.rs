use super::{at, draw};
use crate::pointer::{Phase, Sample};
use crate::ui::window::Main;
use gpui::{App, Entity, Keystroke, Modifiers};

pub fn sketch(points: &[[f32; 3]], main: &Entity<Main>, cx: &mut App) {
    let Some(board) = main.read(cx).board() else { return };
    let [x, y, press] = points[points.len() - 1];
    let phase = match () {
        _ if points.len() == 1 => Phase::Down,
        _ if press == 0. => Phase::Up,
        _ => Phase::Move,
    };
    board.update(cx, |board, cx| board.pen(Sample { phase, at: at([x, y]), press, eraser: false, barrel: false }, cx));
}

pub fn peek(name: &str, main: &Entity<Main>, cx: &App) {
    if let Some(vault) = crate::book::book(cx).read(cx).vault.clone() {
        let mut memory = vibenote_core::cards::Memory::default();
        crate::cloud::cloud(cx).read(cx).recall(&vault.root, &mut memory, cx);
        println!(
            "{name}: {} cards shared, {:?}",
            memory.cards.len(),
            memory.cards.values().map(|trace| (trace.reps, trace.days)).collect::<Vec<_>>()
        );
    }
    let Some(board) = main.read(cx).board() else { return println!("{name}: no page") };
    let board = board.read(cx);
    let items: Vec<_> = board.page.layout.items.iter().map(|item| (&item.id, item.kind, item.x, item.y)).collect();
    println!("{name}: live {} strokes {} texts {:?} items {items:?}", board.live.is_some(), board.page.strokes.len(), board.page.texts);
}

pub fn letter(letter: char) -> Keystroke {
    Keystroke { modifiers: Modifiers::default(), key: letter.to_lowercase().to_string(), key_char: Some(letter.to_string()) }
}

pub fn strike(keys: impl Iterator<Item = Keystroke>, main: &Entity<Main>, cx: &mut App) {
    let Some(handle) = main.read(cx).desk_window() else { return };
    let _ = handle.update(cx, |_, window, cx| {
        for key in keys {
            window.dispatch_keystroke(key, cx);
            draw(window, cx);
        }
    });
}
