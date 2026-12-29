use super::*;

fn vault() -> (tempfile::TempDir, Vault) {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::create(folder.path(), "Notizen").unwrap();
    (folder, vault)
}

fn list(vault: &Vault, folder: &str) -> Vec<(String, u8)> {
    let tree = vault.tree();
    tree.find(folder).unwrap().children.iter().map(|node| (node.name.clone(), node.level)).collect()
}

fn pages(vault: &Vault, names: &[(&str, u8)]) {
    vault.new_folder("", "Uni", Some("#d9501c")).unwrap();
    for (name, level) in names {
        let path = vault.new_page("Uni", name, Form::Board, None, false).unwrap();
        (0..*level).for_each(|_| vault.indent(&path, true).unwrap());
    }
}

#[test]
fn creates_folders_and_pages_in_order() {
    let (_keep, vault) = vault();
    pages(&vault, &[("Zuletzt", 0), ("Anfang", 0)]);
    let doc = vault.new_page("Uni", "Text", Form::Doc, Some("Uni/Zuletzt"), true).unwrap();
    assert_eq!(doc, "Uni/Text.md");
    assert_eq!(list(&vault, "Uni"), [("Zuletzt".into(), 0), ("Text".into(), 1), ("Anfang".into(), 0)]);
    assert_eq!(vault.tree().find("Uni").unwrap().color.as_deref(), Some("#d9501c"));
    assert_eq!(vault.new_page("Uni", "Anfang", Form::Board, None, false).unwrap(), "Uni/Anfang 2");
}

#[test]
fn renames_without_losing_the_place() {
    let (_keep, vault) = vault();
    pages(&vault, &[("A", 0), ("B", 1), ("C", 0)]);
    assert_eq!(vault.rename("Uni/A", "Mathe: 1").unwrap(), "Uni/Mathe 1");
    assert_eq!(vault.rename("Uni/C", "c").unwrap(), "Uni/c");
    assert_eq!(list(&vault, "Uni"), [("Mathe 1".into(), 0), ("B".into(), 1), ("c".into(), 0)]);
    assert_eq!(vault.rename("Uni", "Schule").unwrap(), "Schule");
    assert_eq!(list(&vault, "Schule").len(), 3);
}

#[test]
fn moves_a_page_with_its_children() {
    let (_keep, vault) = vault();
    pages(&vault, &[("A", 0), ("A1", 1), ("A2", 2), ("B", 0)]);
    vault.place("Uni/A", "Uni", None).unwrap();
    assert_eq!(list(&vault, "Uni"), [("B".into(), 0), ("A".into(), 0), ("A1".into(), 1), ("A2".into(), 2)]);
    vault.new_folder("", "Privat", None).unwrap();
    vault.place("Uni/A1", "Privat", None).unwrap();
    assert_eq!(list(&vault, "Privat"), [("A1".into(), 0), ("A2".into(), 1)]);
    vault.place("Uni/A", "Uni", Some("Uni/B")).unwrap();
    assert_eq!(list(&vault, "Uni"), [("A".into(), 0), ("B".into(), 0)]);
    assert!(vault.place("Uni", "Uni", None).is_err());
}

#[test]
fn moves_folders_into_folders() {
    let (_keep, vault) = vault();
    pages(&vault, &[("A", 0)]);
    vault.new_folder("", "Oben", None).unwrap();
    assert_eq!(vault.place("Uni", "Oben", None).unwrap(), "Oben/Uni");
    assert_eq!(list(&vault, "Oben/Uni"), [("A".into(), 0)]);
    assert!(vault.place("Oben", "Oben/Uni", None).is_err());
}

#[test]
fn brings_deleted_things_back() {
    let (_keep, vault) = vault();
    pages(&vault, &[("A", 0), ("B", 1)]);
    vault.delete("Uni/A").unwrap();
    assert_eq!(list(&vault, "Uni"), [("B".into(), 0)]);
    vault.new_page("Uni", "A", Form::Board, None, false).unwrap();
    let gone = vault.trash();
    assert_eq!(gone[0].path, "Uni/A");
    assert_eq!(vault.restore(&gone[0]).unwrap(), "Uni/A 2");
    assert!(vault.trash().is_empty());
    vault.delete("Uni").unwrap();
    vault.purge(&vault.trash()[0]).unwrap();
    assert!(vault.trash().is_empty() && vault.tree().children.is_empty());
}

#[test]
fn opens_an_obsidian_folder_without_touching_it() {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in [("Start.md", "Hallo"), ("Tief/Idee.md", "x"), ("Bilder/a.png", "x"), (".obsidian/app.json", "{}")] {
        files::write(&folder.path().join(path), text.as_bytes()).unwrap();
    }
    let vault = Vault::open(folder.path()).unwrap();
    assert_eq!(list(&vault, ""), [("Tief".into(), 0), ("Start".into(), 0)]);
    assert!(!folder.path().join(NOTEBOOK).exists());
}

#[test]
fn duplicates_pages() {
    let (_keep, vault) = vault();
    pages(&vault, &[("A", 0), ("B", 0)]);
    assert_eq!(vault.duplicate("Uni/A").unwrap(), "Uni/A Kopie");
    assert_eq!(list(&vault, "Uni"), [("A".into(), 0), ("A Kopie".into(), 0), ("B".into(), 0)]);
}
