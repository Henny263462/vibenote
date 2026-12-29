use std::path::Path;
use windows_registry::CURRENT_USER;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B1F0C52-5E0B-4E57-9B0C-2D5A3C1E9F46}_is1";

pub fn note(exe: &Path, version: &str) {
    let Ok(key) = CURRENT_USER.options().read().write().open(KEY) else { return };
    let Ok(folder) = key.get_string("InstallLocation") else { return };
    let same = std::fs::canonicalize(folder).ok().zip(exe.parent().and_then(|folder| std::fs::canonicalize(folder).ok()));
    if same.is_some_and(|(there, here)| there == here) && key.get_string("DisplayVersion").is_ok_and(|known| known != version) {
        let _ = key.set_string("DisplayVersion", version);
    }
}
