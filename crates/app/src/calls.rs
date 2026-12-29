use crate::book::{Book, Told, book};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{App, Context, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use std::path::PathBuf;
use vibenote_bell::Link;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, GetPropW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetPropW, WM_COPYDATA,
};
use windows_sys::w;

const MARK: usize = 0x5642_4e54;
const MOST: u32 = 64 * 1024;

thread_local! {
    static SEND: RefCell<Option<UnboundedSender<Link>>> = const { RefCell::new(None) };
}

fn name() -> *const u16 {
    if std::env::var_os("VIBENOTE_DRIVE").is_some() { w!("VibeNote.Test") } else { w!("VibeNote.Main") }
}

pub fn install(window: &Window, cx: &App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else { return };
    let (send, mut heard) = unbounded();
    SEND.set(Some(send));
    unsafe {
        SetWindowSubclass(raw.hwnd.get() as HWND, Some(hook), 2, 0);
        SetPropW(raw.hwnd.get() as HWND, name(), MARK as _);
    }
    cx.spawn(async move |cx| {
        while let Some(link) = heard.next().await {
            cx.update(|cx| book(cx).update(cx, |book, cx| book.call(link, cx)));
        }
    })
    .detach();
}

unsafe extern "system" fn hook(hwnd: HWND, message: u32, wide: WPARAM, long: LPARAM, _: usize, _: usize) -> LRESULT {
    if message == WM_COPYDATA && long != 0 {
        let data = unsafe { &*(long as *const COPYDATASTRUCT) };
        if data.dwData == MARK && data.cbData <= MOST && !data.lpData.is_null() {
            let bytes = unsafe { std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize) };
            if let Some(link) = std::str::from_utf8(bytes).ok().and_then(Link::read) {
                SEND.with_borrow(|send| send.as_ref().map(|send| send.unbounded_send(link)));
                return 1;
            }
        }
    }
    unsafe { DefSubclassProc(hwnd, message, wide, long) }
}

unsafe extern "system" fn look(hwnd: HWND, found: LPARAM) -> i32 {
    if unsafe { GetPropW(hwnd, name()) } as usize == MARK {
        unsafe { *(found as *mut HWND) = hwnd };
        return 0;
    }
    1
}

pub fn forward(link: &Link) -> bool {
    let mut found: HWND = std::ptr::null_mut();
    unsafe { EnumWindows(Some(look), &mut found as *mut HWND as LPARAM) };
    if found.is_null() {
        return false;
    }
    let text = link.to_string();
    let data = COPYDATASTRUCT { dwData: MARK, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
    let (mut process, mut done) = (0, 0);
    unsafe {
        GetWindowThreadProcessId(found, &mut process);
        AllowSetForegroundWindow(process);
        SendMessageTimeoutW(found, WM_COPYDATA, 0, &data as *const COPYDATASTRUCT as LPARAM, SMTO_ABORTIFHUNG, 3000, &mut done);
    }
    done == 1
}

impl Book {
    pub fn call(&mut self, link: Link, cx: &mut Context<Self>) {
        let root = PathBuf::from(&link.book);
        if self.vault.as_ref().is_some_and(|vault| vault.root == root) {
            self.call = Some(link);
            cx.emit(Told::Called);
        } else if self.saved.books.contains(&root) {
            self.call = Some(link);
            self.open(&root, cx);
        }
    }
}
