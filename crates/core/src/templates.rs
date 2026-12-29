use crate::files;
use crate::page::Page;
use crate::vault::{Form, Node, Vault, title};
use anyhow::Result;
use jiff::Zoned;
use vibenote_lang::{every, t};

pub const FOLDER: &str = "Templates";

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn long_day(when: &Zoned) -> String {
    let day = t(DAYS[when.weekday().to_monday_zero_offset() as usize]);
    let (number, month, year) = (when.day(), t(MONTHS[when.month() as usize - 1]), when.year());
    if vibenote_lang::code() == "de" { format!("{day}, {number}. {month} {year}") } else { format!("{day}, {month} {number}, {year}") }
}

pub fn fill(text: &str, name: &str, when: &Zoned) -> String {
    let (day, clock) = (when.strftime(t("%Y-%m-%d")).to_string(), when.strftime("%H:%M").to_string());
    let words = [("titel", name), ("title", name), ("datum", &day), ("date", &day), ("zeit", &clock), ("time", &clock), ("tag", &long_day(when))];
    words.iter().fold(text.to_string(), |text, (key, value)| text.replace(&format!("{{{{{key}}}}}"), value))
}

pub fn list(tree: &Node) -> Vec<String> {
    let folders = every(FOLDER).collect::<std::collections::BTreeSet<_>>().into_iter().filter_map(|name| tree.find(name));
    folders.flat_map(|folder| folder.pages().into_iter().map(|page| page.path.clone())).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_names_are_translated() {
        assert!(DAYS.iter().chain(&MONTHS).all(|name| vibenote_lang::known(name)));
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
