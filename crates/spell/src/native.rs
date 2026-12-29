use windows::Win32::Globalization::{
    GetLocaleInfoEx, GetUserDefaultLocaleName, ISpellChecker, ISpellCheckerFactory, LOCALE_SLOCALIZEDDISPLAYNAME, SpellCheckerFactory,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::core::{HSTRING, PWSTR};

const NAME: usize = 128;

pub struct Native(ISpellCheckerFactory);

pub struct Tongue(ISpellChecker);

fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|unit| *unit == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

pub fn home() -> String {
    let mut name = [0; NAME];
    unsafe { GetUserDefaultLocaleName(&mut name) };
    text(&name)
}

pub fn name(code: &str) -> String {
    let mut name = [0; NAME];
    let size = unsafe { GetLocaleInfoEx(&HSTRING::from(code), LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut name)) };
    if size > 1 { text(&name) } else { code.into() }
}

unsafe fn take(word: PWSTR) -> Option<String> {
    let text = unsafe { word.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(word.0.cast())) };
    text
}

unsafe fn all(list: &windows::Win32::System::Com::IEnumString) -> Vec<String> {
    let mut out = Vec::new();
    loop {
        let mut word = [PWSTR::null()];
        let mut count = 0;
        let _ = unsafe { list.Next(&mut word, Some(&mut count)) };
        if count == 0 || word[0].is_null() {
            return out;
        }
        out.extend(unsafe { take(word[0]) });
    }
}

impl Native {
    pub fn open() -> Option<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok().map(Self)
        }
    }

    pub fn languages(&self) -> Vec<String> {
        unsafe { self.0.SupportedLanguages().map(|list| all(&list)).unwrap_or_default() }
    }

    pub fn tongue(&self, code: &str) -> Option<Tongue> {
        unsafe { self.0.CreateSpellChecker(&HSTRING::from(code)).ok().map(Tongue) }
    }
}

impl Tongue {
    pub fn knows(&self, word: &str) -> bool {
        let Ok(errors) = (unsafe { self.0.Check(&HSTRING::from(word)) }) else { return true };
        let mut error = None;
        let _ = unsafe { errors.Next(&mut error) };
        error.is_none()
    }

    pub fn suggest(&self, word: &str) -> Vec<String> {
        unsafe { self.0.Suggest(&HSTRING::from(word)).map(|list| all(&list)).unwrap_or_default() }
    }
}
