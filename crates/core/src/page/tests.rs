use super::*;
use crate::model::Paper;

fn board() -> (tempfile::TempDir, Vault, Page) {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::create(folder.path(), "Notizen").unwrap();
    vault.new_folder("", "Uni", None).unwrap();
    let path = vault.new_page("Uni", "Ableitungen", Form::Board, None, false).unwrap();
    let page = Page::load(&vault, &path).unwrap();
    (folder, vault, page)
}

fn stroke(id: &str) -> Arc<Stroke> {
    Arc::new(Stroke { id: id.into(), color: "#ff0000".into(), width: 2., points: vec![[1., 2., 0.5], [3., 4., 0.75]], ..Stroke::default() })
}

#[test]
fn saves_and_loads_a_page() {
    let (_keep, vault, mut page) = board();
    page.add_text("# Kettenregel\n\nf(g(x))", 48., 24.);
    page.layout.background = Paper::Grid;
    page.strokes = Arc::new(vec![stroke("a"), stroke("b")]);
    assert!(page.is_changed());
    page.save(&vault).unwrap();
    assert!(!page.is_changed());
    let again = Page::load(&vault, &page.path).unwrap();
    assert_eq!(&*again.texts["kettenregel.md"], "# Kettenregel\n\nf(g(x))");
    assert_eq!(again.strokes, page.strokes);
    assert_eq!(again.layout.background, Paper::Grid);
    assert!(!again.is_changed());
}

#[test]
fn removes_texts_and_brings_assets_back_after_undo() {
    let (_keep, vault, mut page) = board();
    let id = page.add_text("Weg damit", 0., 0.);
    let src = page.store_asset(&vault, "bild.png", b"x").unwrap();
    assert_eq!(src, "assets/bild.png");
    let image = Item::new(Kind::Image, src, 0., 200.);
    page.layout.items.push(image.clone());
    page.save(&vault).unwrap();
    let file = vault.at("Uni/Ableitungen/assets/bild.png");
    page.remove(&id);
    page.remove(&image.id);
    page.save(&vault).unwrap();
    assert!(!file.exists() && !vault.at("Uni/Ableitungen/weg-damit.md").exists());
    page.layout.items.push(image);
    page.save(&vault).unwrap();
    assert!(file.exists());
}

#[test]
fn adopts_files_from_agents() {
    let (_keep, vault, mut page) = board();
    page.add_text("eins", 48., 24.);
    page.save(&vault).unwrap();
    files::write(&vault.at("Uni/Ableitungen/agent.md"), b"von aussen").unwrap();
    files::write(&vault.at("Uni/Ableitungen/assets/skript.pdf"), b"%PDF").unwrap();
    let again = Page::load(&vault, &page.path).unwrap();
    let kinds: Vec<Kind> = again.layout.items.iter().map(|item| item.kind).collect();
    assert_eq!(kinds, [Kind::Text, Kind::Text, Kind::Pdf]);
    assert!(again.layout.items[1].y > 100.);
}

#[test]
fn keeps_both_sides_of_a_conflict() {
    let (_keep, vault, mut page) = board();
    let id = page.add_text("Anfang\nzwei", 0., 0.);
    page.strokes = Arc::new(vec![stroke("a")]);
    page.save(&vault).unwrap();
    let mut other = Page::load(&vault, &page.path).unwrap();
    let src = page.item(&id).unwrap().src.clone();
    other.texts.insert(src.clone(), "Anfang\nanderer Rechner".into());
    other.strokes = Arc::new(vec![stroke("a"), stroke("fremd")]);
    other.save(&vault).unwrap();
    page.texts.insert(src, "Anfang\ndieser Rechner".into());
    page.strokes = Arc::new(vec![stroke("a"), stroke("eigen")]);
    assert_eq!(page.save(&vault).unwrap(), ["anfang (conflict).md"]);
    let merged = Page::load(&vault, &page.path).unwrap();
    assert_eq!(merged.strokes.len(), 3);
    assert_eq!(merged.texts.len(), 2);
}

#[test]
fn edits_plain_markdown_files() {
    let folder = tempfile::tempdir().unwrap();
    files::write(&folder.path().join("Start.md"), b"Hallo").unwrap();
    let vault = Vault::open(folder.path()).unwrap();
    let mut page = Page::load(&vault, "Start.md").unwrap();
    assert!(!page.is_changed());
    page.texts.insert(String::new(), "Hallo Welt".into());
    page.save(&vault).unwrap();
    assert_eq!(files::read_text(&folder.path().join("Start.md")).unwrap(), "Hallo Welt");
}

#[test]
fn goes_back_to_an_old_version() {
    let (_keep, vault, mut page) = board();
    let id = page.add_text("alt\nzwei", 0., 0.);
    page.save(&vault).unwrap();
    let src = page.item(&id).unwrap().src.clone();
    page.texts.insert(src.clone(), "neu".into());
    page.remember(&vault).unwrap();
    page.save(&vault).unwrap();
    page.remember(&vault).unwrap();
    let versions = page.versions(&vault);
    assert_eq!(versions.len(), 1);
    page.return_to(&versions[0]).unwrap();
    assert_eq!(&*page.texts[&src], "alt\nzwei");
}

#[test]
fn leaves_files_alone_that_a_text_already_shows() {
    let (_keep, vault, page) = board();
    let place = vault.at(&page.path);
    files::write(&place.join("text.md"), "![[Mein Bild.png|300]]\n[Plan](assets/plan%20a.pdf)".as_bytes()).unwrap();
    for name in ["Mein Bild.png", "plan a.pdf", "frei.png"] {
        files::write(&place.join("assets").join(name), b"x").unwrap();
    }
    let page = Page::load(&vault, &page.path).unwrap();
    let names: Vec<&str> = page.layout.items.iter().map(|item| item.src.as_str()).collect();
    assert_eq!(names, ["text.md", "assets/frei.png"]);
}

#[test]
fn keeps_a_sound_as_a_text_box() {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::create(folder.path(), "Notizen").unwrap();
    let path = vault.new_page("", "Bio", Form::Doc, None, false).unwrap();
    let mut page = Page::load(&vault, &path).unwrap();
    let id = page.add_text("![[Anhänge/ton.wav]]", 40., 80.);
    page.save(&vault).unwrap();
    let again = Page::load(&vault, &path).unwrap();
    let item = again.item(&id).unwrap();
    assert_eq!((item.kind, again.text(item).map(|text| &**text)), (Kind::Text, Some("![[Anhänge/ton.wav]]")));
}
