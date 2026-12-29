use crate::board::Board;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{App, Bounds, IntoElement, Pixels, Point, Styled, WeakEntity, Window, canvas, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::Pointer::{
    GetPointerDeviceRects, GetPointerPenInfoHistory, GetPointerType, POINTER_FLAG_CANCELED, POINTER_FLAG_INCONTACT, POINTER_INFO, POINTER_PEN_INFO,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PEN_FLAG_BARREL, PEN_FLAG_ERASER, PEN_FLAG_INVERTED, PEN_MASK_PRESSURE, PT_PEN, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERUP,
    WM_POINTERUPDATE,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub phase: Phase,
    pub at: Point<Pixels>,
    pub press: f32,
    pub eraser: bool,
    pub barrel: bool,
}

struct Aim {
    board: WeakEntity<Board>,
    area: Bounds<Pixels>,
    scale: f32,
    draws: bool,
}

#[derive(Default)]
struct State {
    send: Option<UnboundedSender<Sample>>,
    aim: Option<Aim>,
    shields: Vec<Bounds<Pixels>>,
    down: Option<u32>,
    last: Option<Sample>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

pub fn install(window: &Window, cx: &App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
    let (send, mut heard) = unbounded();
    STATE.with_borrow_mut(|state| state.send = Some(send));
    unsafe { SetWindowSubclass(handle.hwnd.get() as HWND, Some(hook), 1, 0) };
    cx.spawn(async move |cx| {
        while let Some(sample) = heard.next().await {
            let board = STATE.with_borrow(|state| state.aim.as_ref().map(|aim| aim.board.clone()));
            if let Some(board) = board {
                let _ = board.update(cx, |board, cx| board.pen(sample, cx));
            }
        }
    })
    .detach();
}

pub fn aim(board: WeakEntity<Board>, area: Bounds<Pixels>, scale: f32, draws: bool) {
    STATE.with_borrow_mut(|state| {
        state.aim = Some(Aim { board, area, scale, draws });
        state.shields.clear();
    });
}

pub fn shield() -> impl IntoElement {
    canvas(|_, _, _| {}, |area, (), _, _| STATE.with_borrow_mut(|state| state.shields.push(area))).absolute().top_0().left_0().size_full()
}

unsafe extern "system" fn hook(hwnd: HWND, message: u32, wide: WPARAM, long: LPARAM, _: usize, _: usize) -> LRESULT {
    let ours = matches!(message, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERCAPTURECHANGED);
    if ours && take(hwnd, message, (wide & 0xffff) as u32) {
        return 0;
    }
    unsafe { DefSubclassProc(hwnd, message, wide, long) }
}

fn take(hwnd: HWND, message: u32, id: u32) -> bool {
    let mut kind = 0;
    if unsafe { GetPointerType(id, &mut kind) } == 0 || kind != PT_PEN {
        return false;
    }
    STATE.with_borrow_mut(|state| {
        let down = state.down == Some(id);
        if message == WM_POINTERCAPTURECHANGED {
            if down {
                finish(state);
            }
            return down;
        }
        let Some(aim) = &state.aim else { return false };
        let samples = read(hwnd, id, aim.scale, if message == WM_POINTERDOWN { 1 } else { 64 });
        let Some((first, _)) = samples.first().copied() else { return down };
        let inside = aim.draws && aim.area.contains(&first.at) && !state.shields.iter().any(|shield| shield.contains(&first.at));
        if message == WM_POINTERDOWN {
            if inside {
                state.down = Some(id);
                tell(state, Sample { phase: Phase::Down, ..first });
            }
            return inside;
        }
        if !down {
            return false;
        }
        for (sample, touching) in samples {
            if touching {
                tell(state, sample);
            }
        }
        if message == WM_POINTERUP {
            finish(state);
        }
        true
    })
}

fn finish(state: &mut State) {
    state.down = None;
    if let Some(last) = state.last.take() {
        tell(state, Sample { phase: Phase::Up, ..last });
    }
}

fn tell(state: &mut State, sample: Sample) {
    state.last = Some(sample);
    if let Some(send) = &state.send {
        let _ = send.unbounded_send(sample);
    }
}

fn read(hwnd: HWND, id: u32, scale: f32, most: u32) -> Vec<(Sample, bool)> {
    let mut found: Vec<POINTER_PEN_INFO> = vec![unsafe { std::mem::zeroed() }; most as usize];
    let mut count = most;
    if unsafe { GetPointerPenInfoHistory(id, &mut count, found.as_mut_ptr()) } == 0 {
        return Vec::new();
    }
    found.truncate(count.min(most) as usize);
    found
        .iter()
        .rev()
        .map(|info| {
            let flags = info.pointerInfo.pointerFlags;
            let touching = flags & POINTER_FLAG_INCONTACT != 0 && flags & POINTER_FLAG_CANCELED == 0;
            let press = if info.penMask & PEN_MASK_PRESSURE != 0 { (info.pressure as f32 / 1024.).clamp(0.02, 1.) } else { 0.5 };
            let eraser = info.penFlags & (PEN_FLAG_ERASER | PEN_FLAG_INVERTED) != 0;
            let sample =
                Sample { phase: Phase::Move, at: place(hwnd, &info.pointerInfo, scale), press, eraser, barrel: info.penFlags & PEN_FLAG_BARREL != 0 };
            (sample, touching)
        })
        .collect()
}

fn place(hwnd: HWND, info: &POINTER_INFO, scale: f32) -> Point<Pixels> {
    let mut corner = POINT { x: 0, y: 0 };
    unsafe { ScreenToClient(hwnd, &mut corner) };
    let (mut device, mut screen): (RECT, RECT) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    let known = unsafe { GetPointerDeviceRects(info.sourceDevice, &mut device, &mut screen) } != 0
        && device.right > device.left
        && device.bottom > device.top;
    let raw = info.ptPixelLocation;
    let fine = |at: i32, from: (i32, i32), to: (i32, i32)| to.0 as f32 + (at - from.0) as f32 * (to.1 - to.0) as f32 / (from.1 - from.0) as f32;
    let (mut x, mut y) = (raw.x as f32, raw.y as f32);
    if known {
        let exact = info.ptHimetricLocation;
        let (fx, fy) = (
            fine(exact.x, (device.left, device.right), (screen.left, screen.right)),
            fine(exact.y, (device.top, device.bottom), (screen.top, screen.bottom)),
        );
        if (fx - x).abs() < 2. && (fy - y).abs() < 2. {
            (x, y) = (fx, fy);
        }
    }
    point(px((x + corner.x as f32) / scale), px((y + corner.y as f32) / scale))
}
