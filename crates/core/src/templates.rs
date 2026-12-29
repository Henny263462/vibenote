use crate::files;
use crate::page::Page;
use crate::vault::{Form, Node, Vault, join, split, title};
use anyhow::Result;
use jiff::Zoned;

pub const FOLDER: &str = "Vorlagen";
pub const DIARY: &str = "Tagebuch";

const DAYS: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

pub fn long_day(when: &Zoned) -> String {
    let day = DAYS[when.weekday().to_monday_zero_offset() as usize];
    format!("{day}, {}. {} {}", when.day(), MONTHS[when.month() as usize - 1], when.year())
}

pub fn fill(text: &str, name: &str, when: &Zoned) -> String {
    let (day, clock) = (when.strftime("%d.%m.%Y").to_string(), when.strftime("%H:%M").to_string());
    let words = [("titel", name), ("title", name), ("datum", &day), ("date", &day), ("zeit", &clock), ("time", &clock), ("tag", &long_day(when))];
    words.iter().fold(text.to_string(), |text, (key, value)| text.replace(&format!("{{{{{key}}}}}"), value))
}

pub fn list(tree: &Node) -> Vec<String> {
    tree.find(FOLDER).map(|folder| folder.pages().into_iter().map(|page| page.path.clone()).collect()).unwrap_or_default()
}

pub fn apply(vault: &Vault, template: &str, page: &str, when: &Zoned) -> Result<()> {
    let (Some(from), Some(to)) = (vault.form(template), vault.form(page)) else { return Ok(()) };
    let name = title(page);
    if from == Form::Board && to == Form::Board {
        let (place, target) = (vault.at(template), vault.at(page));
        for entry in std::fs::read_dir(&place)?.flatten() {
            if entry.file_name() != crate::model::LAYOUT {
                files::copy_all(&entry.path(), &target.join(entry.file_name()))?;
            }
        }
        let source = Page::load(vault, template)?;
        let mut new = Page::load(vault, page)?;
        new.layout.items = source.layout.items.iter().map(|item| crate::model::Item { id: crate::ids::fresh(), ..item.clone() }).collect();
        new.layout.background = source.layout.background;
        new.texts = source.texts.iter().map(|(src, text)| (src.clone(), fill(text, name, when).into())).collect();
        new.save(vault)?;
        return Ok(());
    }
    let source = Page::load(vault, template)?;
    let text = if from == Form::Doc { source.texts.get("").map(|text| text.to_string()).unwrap_or_default() } else { source.plain() };
    let text = fill(&text, name, when);
    let mut new = Page::load(vault, page)?;
    match to {
        Form::Doc => drop(new.texts.insert(String::new(), text.into())),
        _ => drop(new.add_text(&text, 0., 0.)),
    }
    new.save(vault)?;
    Ok(())
}

pub fn today(vault: &Vault, when: &Zoned) -> Result<String> {
    let name = when.strftime("%Y-%m-%d").to_string();
    let path = join(DIARY, &format!("{name}.md"));
    if vault.form(&path).is_some() {
        return Ok(path);
    }
    let board = join(DIARY, &name);
    if vault.form(&board).is_some() {
        return Ok(board);
    }
    if vault.form(DIARY).is_none() {
        vault.new_folder("", DIARY, None)?;
    }
    let path = vault.new_page(DIARY, &name, Form::Doc, None, false)?;
    let tree = vault.tree();
    let template = list(&tree).into_iter().find(|template| title(split(template).1) == DIARY);
    match template {
        Some(template) => apply(vault, &template, &path, when)?,
        None => files::write(&vault.at(&path), format!("# {}\n\n", long_day(when)).as_bytes())?,
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_a_diary_page_from_a_template() {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::create(folder.path(), "N").unwrap();
        let when: Zoned = "2026-12-29T08:05[Europe/Berlin]".parse().unwrap();
        files::write(&folder.path().join("Vorlagen/Tagebuch.md"), b"# {{tag}}\n{{titel}} um {{zeit}}").unwrap();
        let path = today(&vault, &when).unwrap();
        assert_eq!(path, "Tagebuch/2026-12-29.md");
        assert_eq!(files::read_text(&vault.at(&path)).unwrap(), "# Dienstag, 29. Dezember 2026\n2026-12-29 um 08:05");
        assert_eq!(today(&vault, &when).unwrap(), path);
    }

    #[test]
    fn copies_a_board_template() {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::create(folder.path(), "N").unwrap();
        vault.new_folder("", FOLDER, None).unwrap();
        let from = vault.new_page(FOLDER, "Cornell", Form::Board, None, false).unwrap();
        let mut page = Page::load(&vault, &from).unwrap();
        page.add_text("Thema {{titel}}", 10., 20.);
        page.save(&vault).unwrap();
        let to = vault.new_page("", "Bio", Form::Board, None, false).unwrap();
        apply(&vault, &from, &to, &Zoned::now()).unwrap();
        let new = Page::load(&vault, &to).unwrap();
        assert_eq!(new.layout.items.len(), 1);
        assert_eq!(new.plain(), "Thema Bio");
    }
}
