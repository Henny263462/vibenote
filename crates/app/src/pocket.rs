use gpui::{App, ClipboardItem};

#[cfg(feature = "drive")]
thread_local! {
    static OWN: std::cell::RefCell<Option<ClipboardItem>> = const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "drive")]
pub fn put(item: ClipboardItem, _: &mut App) {
    OWN.set(Some(item));
}

#[cfg(feature = "drive")]
pub fn take(_: &App) -> Option<ClipboardItem> {
    OWN.with_borrow(Clone::clone)
}

#[cfg(not(feature = "drive"))]
pub fn put(item: ClipboardItem, cx: &mut App) {
    cx.write_to_clipboard(item);
}

#[cfg(not(feature = "drive"))]
pub fn take(cx: &App) -> Option<ClipboardItem> {
    cx.read_from_clipboard()
}

pub fn text(text: String, cx: &mut App) {
    put(ClipboardItem::new_string(text), cx);
}
