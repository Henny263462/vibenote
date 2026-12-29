use super::{Setup, Size};
use crate::pdf::Book;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DEVMODEW, DIB_RGB_COLORS, DM_ORIENTATION, DM_PAPERSIZE, DeleteDC, GetDeviceCaps, HDC, LOGPIXELSX,
    LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY, SetStretchBltMode, StretchDIBits,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::Controls::Dialogs::{
    PD_COLLATE, PD_NOCURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_RETURNDC, PD_RETURNDEFAULT, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGW, PrintDlgW,
};

const FINE: f32 = 300.;
const HALFTONE: i32 = 4;

struct Ask(PRINTDLGW);

impl Drop for Ask {
    fn drop(&mut self) {
        unsafe {
            GlobalFree(self.0.hDevMode);
            GlobalFree(self.0.hDevNames);
            if !self.0.hDC.is_null() {
                DeleteDC(self.0.hDC);
            }
        }
    }
}

fn form(size: Size) -> i16 {
    match size {
        Size::Letter => 1,
        Size::A3 => 8,
        Size::A4 => 9,
        Size::A5 => 11,
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn print(owner: isize, data: &[u8], name: &str, setup: &Setup) -> Result<bool, String> {
    let book = Book::new(data.to_vec()).ok_or("PDF")?;
    let count = book.sizes.len() as u16;
    let mut ask = Ask(PRINTDLGW { lStructSize: size_of::<PRINTDLGW>() as u32, Flags: PD_RETURNDEFAULT, ..Default::default() });
    unsafe {
        if PrintDlgW(&mut ask.0) != 0 && !ask.0.hDevMode.is_null() {
            let mode = GlobalLock(ask.0.hDevMode).cast::<DEVMODEW>();
            if let Some(mode) = mode.as_mut() {
                mode.dmFields |= DM_ORIENTATION | DM_PAPERSIZE;
                mode.Anonymous1.Anonymous1.dmOrientation = if book.sizes[0].0 > book.sizes[0].1 { 2 } else { 1 };
                mode.Anonymous1.Anonymous1.dmPaperSize = form(setup.size);
            }
            GlobalUnlock(ask.0.hDevMode);
        }
        ask.0.Flags = PD_RETURNDC | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_USEDEVMODECOPIESANDCOLLATE | PD_COLLATE;
        ask.0.hwndOwner = owner as HWND;
        (ask.0.nMinPage, ask.0.nMaxPage, ask.0.nFromPage, ask.0.nToPage) = (1, count, 1, count);
        if PrintDlgW(&mut ask.0) == 0 || ask.0.hDC.is_null() {
            return Ok(false);
        }
    }
    let some = ask.0.Flags & PD_PAGENUMS != 0;
    let range = if some { ask.0.nFromPage.max(1) as usize - 1..ask.0.nToPage.min(count) as usize } else { 0..count as usize };
    send(ask.0.hDC, &book, range, name, None).map(|()| true)
}

fn send(dc: HDC, book: &Book, range: std::ops::Range<usize>, name: &str, file: Option<&str>) -> Result<(), String> {
    let (title, file) = (wide(name), file.map(wide));
    let info = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: title.as_ptr(),
        lpszOutput: file.as_ref().map_or(null(), |file| file.as_ptr()),
        lpszDatatype: null(),
        fwType: 0,
    };
    let failed = || std::io::Error::last_os_error().to_string();
    unsafe {
        if StartDocW(dc, &info) <= 0 {
            return Err(failed());
        }
        for index in range {
            if StartPage(dc) <= 0 || !leaf(dc, book, index) || EndPage(dc) <= 0 {
                let why = failed();
                AbortDoc(dc);
                return Err(why);
            }
        }
        if EndDoc(dc) <= 0 { Err(failed()) } else { Ok(()) }
    }
}

unsafe fn leaf(dc: HDC, book: &Book, index: usize) -> bool {
    let caps = |what: u32| unsafe { GetDeviceCaps(dc, what as i32) } as f32;
    let (across, down) = (caps(LOGPIXELSX).max(72.) / 72., caps(LOGPIXELSY).max(72.) / 72.);
    let paper = (caps(PHYSICALWIDTH) / across, caps(PHYSICALHEIGHT) / down);
    let own = book.sizes[index];
    let turned = (own.0 > own.1) != (paper.0 > paper.1);
    let Some(mut image) = book.image(index, FINE.min(across * 72.) / 72.) else { return false };
    let mut size = own;
    if turned {
        (image, size) = (image::imageops::rotate90(&image), (own.1, own.0));
    }
    let fit = (paper.0 / size.0).min(paper.1 / size.1).min(1.);
    let (wide, high) = (size.0 * fit * across, size.1 * fit * down);
    let left = (paper.0 * across - wide) / 2. - caps(PHYSICALOFFSETX);
    let top = (paper.1 * down - high) / 2. - caps(PHYSICALOFFSETY);
    image.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
    let head = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: image.width() as i32,
        biHeight: -(image.height() as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..Default::default()
    };
    let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
    let place = [left, top, wide, high].map(|side| side.round() as i32);
    let from = (image.width() as i32, image.height() as i32);
    unsafe {
        SetStretchBltMode(dc, HALFTONE);
        let bits = image.as_raw().as_ptr().cast();
        StretchDIBits(dc, place[0], place[1], place[2], place[3], 0, 0, from.0, from.1, bits, &info, DIB_RGB_COLORS, SRCCOPY) > 0
    }
}

pub fn owner(window: &gpui::Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(raw)) => raw.hwnd.get(),
        _ => null_mut::<u8>() as isize,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::CreateDCW;

    #[test]
    #[ignore = "needs the printer Microsoft Print to PDF"]
    fn prints_into_a_file() {
        let (from, to) = (std::env::var("PRINT_FROM").unwrap(), std::env::var("PRINT_TO").unwrap());
        let book = Book::new(std::fs::read(from).unwrap()).unwrap();
        let name = wide("Microsoft Print to PDF");
        let dc = unsafe { CreateDCW(wide("WINSPOOL").as_ptr(), name.as_ptr(), null(), null()) };
        assert!(!dc.is_null());
        send(dc, &book, 0..book.sizes.len(), "Test", Some(&to)).unwrap();
        unsafe { DeleteDC(dc) };
    }
}
