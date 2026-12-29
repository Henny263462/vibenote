use super::{Index, resolve::bare};
use crate::files;
use crate::vault::{Form, Vault, join};
use anyhow::Result;

pub fn relink(vault: &Vault, before: &Index, after: &Index, moved: &[(String, String)]) -> Result<usize> {
    let mut changed = 0;
    for note in before.notes.values() {
        let home = follow(&note.path, moved);
        let leaf = note.form == Form::Doc || home.ends_with(".md");
        let linked = note.parts.iter().filter(|part| part.text.contains("[["));
        for part in linked.take(if leaf { 1 } else { usize::MAX }) {
            let path = vault.at(&if leaf { home.clone() } else { join(&home, &part.src) });
            let Ok(text) = files::read_text(&path) else { continue };
            let new = rewrite(&text, |target| {
                let old = before.resolve(target, &note.path)?;
                let new = follow(&old.path, moved);
                if new == old.path && home == note.path || !after.notes.contains_key(&new) {
                    return None;
                }
                let kept = after.resolve(target, &home).is_some_and(|found| found.path == new);
                (!kept).then(|| after.name_for(&new))
            });
            if let Some(new) = new {
                files::write(&path, new.as_bytes())?;
                changed += 1;
            }
        }
    }
    Ok(changed)
}

pub fn follow(path: &str, moved: &[(String, String)]) -> String {
    moved.iter().fold(path.to_string(), |path, (from, to)| match path.strip_prefix(from.as_str()) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{to}{rest}"),
        _ => path,
    })
}

fn rewrite(text: &str, new_name: impl Fn(&str) -> Option<String>) -> Option<String> {
    let (mut out, mut at, mut changed) = (String::with_capacity(text.len()), 0, false);
    while let Some(open) = text[at..].find("[[").map(|index| at + index + 2) {
        let Some(close) = text[open..].find("]]").map(|index| open + index) else { break };
        let inner = &text[open..close];
        let target = inner.split('|').next().unwrap_or_default();
        out.push_str(&text[at..open]);
        match new_name(target).filter(|_| !inner.contains('\n') && !bare(target).is_empty()) {
            Some(name) => {
                let anchor = target.find('#').map_or("", |index| &target[index..]);
                out.push_str(&name);
                out.push_str(anchor);
                out.push_str(&inner[target.len()..]);
                changed = true;
            }
            None => out.push_str(inner),
        }
        at = close;
    }
    out.push_str(&text[at..]);
    changed.then_some(out)
}
