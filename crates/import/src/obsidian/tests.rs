use super::*;
use std::fs;
use vibenote_core::model::Kind;
use vibenote_core::page::Page;

fn put(root: &Path, path: &str, text: &str) {
    let place = root.join(path);
    fs::create_dir_all(place.parent().unwrap()).unwrap();
    fs::write(place, text).unwrap();
}

const BOARD: &str = r##"{"nodes":[
    {"id":"g","type":"group","x":-140,"y":-90,"width":900,"height":500,"label":"Plan","color":"4"},
    {"id":"a","type":"text","x":-100,"y":-40,"width":250,"height":60,"text":"# Start\nlos"},
    {"id":"b","type":"file","x":300,"y":0,"width":300,"height":200,"file":"Bilder/foto.png"},
    {"id":"c","type":"file","x":300,"y":240,"width":300,"height":100,"file":"Mathe/Ableitung.md"},
    {"id":"d","type":"link","x":0,"y":300,"width":200,"height":60,"url":"https://example.org"}],
    "edges":[{"id":"e","fromNode":"a","fromSide":"right","toNode":"b","toSide":"left","label":"dann","color":"#ff0000"}]}"##;

fn sample() -> (tempfile::TempDir, Vault, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::create(&folder.path().join("Notizen"), "Notizen").unwrap();
    let source = folder.path().join("Mein Vault");
    put(
        &source,
        "Start.md",
        "[[Ableitung]] ![[foto.png]] [[Karte.canvas|die Karte]] ![[Karte.canvas]] ![[Skizze.excalidraw|400]] [[Skizze.excalidraw.md]]",
    );
    put(&source, "Mathe/Ableitung.md", "---\ntags: [a]\n---\nText");
    put(&source, "Bilder/foto.png", "kein echtes Bild");
    put(&source, "Mathe/Karte.canvas", BOARD);
    put(&source, "Kaputt.canvas", "{");
    put(&source, "Skizze.excalidraw.md", "Notiz\n# Excalidraw Data\n```json\n{\"elements\":[{\"type\":\"text\",\"text\":\"Hallo\"}]}\n```");
    put(&source, ".obsidian/app.json", "{}");
    put(&source, ".trash/weg.md", "weg");
    let marks = r#"{"items":[{"type":"group","items":[{"type":"file","path":"Mathe/Ableitung.md"}]},{"type":"file","path":"Mathe/Karte.canvas"},
        {"type":"file","path":"fehlt.md"},{"type":"search","query":"x"}]}"#;
    put(&source, ".obsidian/bookmarks.json", marks);
    (folder, vault, source)
}

#[test]
fn copies_notes_and_leaves_the_source_alone() {
    let (_folder, vault, source) = sample();
    let report = obsidian(&vault, &source, &Count::default()).unwrap();
    assert_eq!((report.home.as_str(), report.pages, report.files), ("Mein Vault", 4, 1));
    assert_eq!(report.starred, ["Mein Vault/Mathe/Ableitung.md", "Mein Vault/Mathe/Karte.md"]);
    assert_eq!(report.problems.len(), 1);
    let start = fs::read_to_string(vault.at("Mein Vault/Start.md")).unwrap();
    assert_eq!(start, "[[Ableitung]] ![[foto.png]] [[Karte|die Karte]] ![[Karte]] ![[Skizze|400]] [[Skizze]]");
    assert!(!vault.at("Mein Vault/.obsidian").exists() && !vault.at("Mein Vault/.trash").exists());
    assert!(fs::read_to_string(source.join("Start.md")).unwrap().contains("Karte.canvas"));
    assert_eq!(fs::read_dir(vault.root.join(".vibenote")).unwrap().count(), 0);
    assert_eq!(obsidian(&vault, &source, &Count::default()).unwrap().home, "Mein Vault 2");
}

#[test]
fn turns_a_canvas_into_a_free_page() {
    let (_folder, vault, source) = sample();
    obsidian(&vault, &source, &Count::default()).unwrap();
    let page = Page::load(&vault, "Mein Vault/Mathe/Karte.md").unwrap();
    let texts: Vec<&str> = page.layout.items.iter().filter_map(|item| page.text(item)).map(|text| &**text).collect();
    assert_eq!(texts, ["", "Plan", "# Start\nlos", "![[Mathe/Ableitung]]", "https://example.org", "dann"]);
    let image = page.layout.items.iter().find(|item| item.kind == Kind::Image).unwrap();
    assert_eq!((image.x, image.w), (440., Some(300.)));
    assert!(image.src == "Bilder/foto.png");
    assert!(!vault.at("Mein Vault/Mathe/Karte").exists());
    assert_eq!(page.strokes.len(), 2);
    assert!(page.layout.items.iter().any(|item| item.kind == Kind::Ink));
    assert!(page.strokes.iter().any(|stroke| stroke.color == "#ff0000"));
}

#[test]
fn refuses_its_own_notebook_and_empty_folders() {
    let (folder, vault, _) = sample();
    assert!(obsidian(&vault, folder.path(), &Count::default()).is_err());
    assert!(obsidian(&vault, &vault.root, &Count::default()).is_err());
    let empty = tempfile::tempdir().unwrap();
    assert!(obsidian(&vault, empty.path(), &Count::default()).is_err());
    assert_eq!(fs::read_dir(vault.root.join(".vibenote")).unwrap().count(), 0);
}
