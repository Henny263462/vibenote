mod player;
mod recorder;
#[cfg(test)]
mod tests;

pub use player::{Player, length};
pub use recorder::{Fault, Recorder, Source};

use std::path::Path;
use windows::Storage::StorageFile;
use windows::core::HSTRING;

fn stored(path: &Path) -> windows::core::Result<StorageFile> {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    StorageFile::GetFileFromPathAsync(&HSTRING::from(full.as_os_str()))?.join()
}
