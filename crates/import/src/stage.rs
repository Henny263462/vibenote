use anyhow::{Context, Result};
use std::path::PathBuf;
use std::time::Duration;
use vibenote_core::model::{FolderMeta, GROUP, SECTION};
use vibenote_core::names::{clean, free};
use vibenote_core::vault::Vault;
use vibenote_core::{files, ids};
use vibenote_lang::t;

const FRONT: &str = "import-";
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Stage {
    pub place: PathBuf,
}

impl Stage {
    pub fn new(vault: &Vault) -> Result<Self> {
        sweep(vault);
        let place = vault.private(&format!("{FRONT}{}", ids::fresh().to_lowercase()));
        std::fs::create_dir_all(&place).context(t("The folder for the import cannot be created"))?;
        Ok(Self { place })
    }

    pub fn recast(&self, paths: &[String]) -> Vec<String> {
        let Ok(vault) = Vault::open(&self.place) else { return Vec::new() };
        let mut problems = Vec::new();
        for path in paths {
            match vault.recast(path).and_then(|_| Ok(std::fs::remove_dir_all(vault.at(path))?)) {
                Ok(()) => {}
                Err(error) => problems.push(format!("{path}: {error:#}")),
            }
        }
        problems
    }

    pub fn finish(self, vault: &Vault, name: &str) -> Result<String> {
        if !self.place.join(GROUP).exists() && !self.place.join(SECTION).exists() {
            files::write_json(&self.place.join(GROUP), &meta("group"))?;
        }
        let home = free(&vault.root, &clean(name), "");
        files::rename(&self.place, &vault.root.join(&home)).context(t("The imported notes cannot be moved into place"))?;
        Ok(home)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if self.place.exists() {
            let _ = std::fs::remove_dir_all(&self.place);
        }
    }
}

fn sweep(vault: &Vault) {
    for entry in std::fs::read_dir(vault.private("")).into_iter().flatten().flatten() {
        let left = entry.file_name().to_string_lossy().starts_with(FRONT);
        let old = || entry.metadata().and_then(|about| about.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|age| age > OLD));
        if left && old() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

pub fn meta(kind: &str) -> FolderMeta {
    FolderMeta { format: format!("vibenote/{kind}@1"), id: ids::fresh(), ..FolderMeta::default() }
}
