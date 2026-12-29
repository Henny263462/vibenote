use anyhow::{Context, Result};
use serde::{Serialize, de::DeserializeOwned};
use std::fs;
use std::path::Path;

pub const PARTIAL: &str = ".vibenote-tmp";

pub fn write(path: &Path, data: &[u8]) -> Result<()> {
    if fs::read(path).is_ok_and(|old| old == data) {
        return Ok(());
    }
    let folder = path.parent().context("Datei ohne Ordner")?;
    let name = path.file_name().context("Datei ohne Namen")?.to_string_lossy();
    fs::create_dir_all(folder)?;
    let partial = folder.join(format!(".{name}{PARTIAL}"));
    fs::write(&partial, data).with_context(|| format!("{} lässt sich nicht schreiben", path.display()))?;
    rename(&partial, path).with_context(|| format!("{} lässt sich nicht ersetzen", path.display()))
}

pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = Ok(());
    for wait in [0, 15, 40, 90, 200] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        last = fs::rename(from, to);
        if last.is_ok() {
            break;
        }
    }
    last
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut data = serde_json::to_vec_pretty(value)?;
    data.push(b'\n');
    write(path, &data)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let data = fs::read(path).with_context(|| format!("{} lässt sich nicht lesen", path.display()))?;
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
    serde_json::from_slice(data).with_context(|| format!("{} ist beschädigt", path.display()))
}

pub fn read_text(path: &Path) -> Result<String> {
    let data = fs::read(path).with_context(|| format!("{} lässt sich nicht lesen", path.display()))?;
    let text = String::from_utf8_lossy(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data));
    Ok(text.replace("\r\n", "\n"))
}

pub fn copy_all(from: &Path, to: &Path) -> Result<()> {
    if from.is_file() {
        fs::copy(from, to)?;
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy_all(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_whole_files_and_leaves_no_rest() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tief/drin/a.json");
        write_json(&path, &vec![1, 2]).unwrap();
        write_json(&path, &vec![3]).unwrap();
        assert_eq!(read_json::<Vec<i32>>(&path).unwrap(), [3]);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn reads_files_from_other_editors() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.md");
        fs::write(&path, b"\xef\xbb\xbfeins\r\nzwei").unwrap();
        assert_eq!(read_text(&path).unwrap(), "eins\nzwei");
    }
}
