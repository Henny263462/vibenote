use super::*;
use crate::index::Index;
use crate::model::{Item, Kind, Paper, Stroke};
use crate::page::Page;
use std::sync::Arc;

fn vault() -> (tempfile::TempDir, Vault) {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::create(folder.path(), "Notizen").unwrap();
    vault.new_folder("", "Uni", None).unwrap();
    (folder, vault)
}

fn stroke(x: f32) -> Arc<Vec<Arc<Stroke>>> {
    let points = vec![[x, 2., 0.5], [x + 30., 4.25, 0.75]];
    Arc::new(vec![Arc::new(Stroke { id: "a".into(), color: "auto".into(), width: 2., points, ..Stroke::default() })])
}

fn board(vault: &Vault, name: &str, text: &str, after: Option<&str>) -> Page {
    let path = vault.new_page("Uni", name, Form::Board, after, after.is_some()).unwrap();
    let mut page = Page::load(vault, &path).unwrap();
    page.add_text(text, 10., 20.);
    page.save(vault).unwrap();
    page
}

fn names(vault: &Vault, folder: &str) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(vault.at(folder)).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn renews_all_old_pages() {
    let (_keep, vault) = vault();
    let mut one = board(&vault, "Eins", "Siehe [[Zwei]] und ![[assets/bild.png]]", None);
    one.store_asset(&vault, "bild.png", b"x").unwrap();
    one.strokes = stroke(11.);
    one.layout.background = Paper::Grid;
    one.save(&vault).unwrap();
    board(&vault, "Zwei", "Zurück zu [[Uni/Eins]]", Some("Uni/Eins"));
    let file = vault.at("Uni/Zwei").join("layout.json");
    files::write(&file, files::read_text(&file).unwrap().replace("vibenote/page@1", "blatt/page@1").as_bytes()).unwrap();
    let tree = vault.tree();
    assert_eq!(vault.old_pages(&tree), ["Uni/Eins", "Uni/Zwei"]);
    let done = vault.renew(&Default::default()).unwrap();
    assert_eq!(done.kept, Vec::<String>::new());
    assert_eq!(done.moved, [("Uni/Eins".to_string(), "Uni/Eins.md".to_string()), ("Uni/Zwei".into(), "Uni/Zwei.md".into())]);
    let tree = vault.tree();
    let pages: Vec<_> = tree.pages().into_iter().map(|page| (page.path.as_str(), page.level, page.form)).collect();
    assert_eq!(pages, [("Uni/Eins.md", 0, Form::Doc), ("Uni/Zwei.md", 1, Form::Doc)]);
    let index = Index::build(&vault, &tree, &Index::default());
    assert_eq!(index.resolve("Zwei", "Uni/Eins.md").unwrap().path, "Uni/Zwei.md");
    assert_eq!(index.resolve("Uni/Eins", "Uni/Zwei.md").unwrap().path, "Uni/Eins.md");
    let page = Page::load(&vault, "Uni/Eins.md").unwrap();
    assert_eq!((page.strokes.len(), page.layout.background), (1, Paper::Grid));
    assert!(vault.private("replaced").join("Uni~Eins/assets/bild.png").is_file());
    assert_eq!(vault.renew(&Default::default()).unwrap(), Renewed::default());
}

#[test]
fn leaves_what_it_cannot_read() {
    let (_keep, vault) = vault();
    let mut ink = board(&vault, "Tinte", "Text", None);
    ink.strokes = stroke(1.);
    ink.save(&vault).unwrap();
    let drawing = ink.layout.items.iter().find(|item| item.kind == Kind::Ink).unwrap().src.clone();
    files::write(&vault.at("Uni/Tinte").join(drawing), b"{ broken").unwrap();
    board(&vault, "Fremd", "Text", None);
    files::write(&vault.at("Uni/Fremd/daten.json"), b"{}").unwrap();
    files::write(&vault.at("Uni/Spiel/layout.json"), b"{\"rooms\": 3}").unwrap();
    let before = names(&vault, "Uni");
    for _ in 0..2 {
        assert_eq!(vault.renew(&Default::default()).unwrap(), Renewed { moved: Vec::new(), kept: vec!["Uni/Tinte".into(), "Uni/Fremd".into()] });
    }
    assert_eq!(names(&vault, "Uni"), before);
    assert!(vault.at("Uni/Spiel/layout.json").is_file());
}

#[test]
fn keeps_empty_pages_and_new_names() {
    let (_keep, vault) = vault();
    vault.new_page("Uni", "Leer", Form::Board, None, false).unwrap();
    board(&vault, "Doppelt", "alt", None);
    files::write(&vault.at("Uni/Doppelt.md"), b"neu").unwrap();
    board(&vault, "Links", "[[Uni/Doppelt]]", None);
    let done = vault.renew(&Default::default()).unwrap();
    assert_eq!(done.moved.len(), 3);
    assert!(files::read_text(&vault.at("Uni/Leer.md")).unwrap().contains("created: "));
    assert_eq!(files::read_text(&vault.at("Uni/Doppelt.md")).unwrap(), "neu");
    assert!(files::read_text(&vault.at("Uni/Doppelt 2.md")).unwrap().contains("alt"));
}

#[test]
fn keeps_the_history() {
    let (_keep, vault) = vault();
    let mut page = board(&vault, "Alt", "erste Fassung", None);
    page.layout.items.push(Item::new(Kind::File, "assets/a.zip", 900., 20.));
    page.store_asset(&vault, "a.zip", b"x").unwrap();
    page.strokes = stroke(11.);
    page.save(&vault).unwrap();
    page.remember(&vault).unwrap();
    let src = page.layout.items[0].src.clone();
    page.texts.insert(src, "zweite Fassung".into());
    page.save(&vault).unwrap();
    vault.renew(&Default::default()).unwrap();
    let mut page = Page::load(&vault, "Uni/Alt.md").unwrap();
    assert_eq!(&*page.texts[""], "zweite Fassung");
    let versions = page.versions(&vault);
    assert_eq!(versions.len(), 1);
    page.return_to(&versions[0]).unwrap();
    page.save(&vault).unwrap();
    let back = Page::load(&vault, "Uni/Alt.md").unwrap();
    assert_eq!((&*back.texts[""], back.strokes.len(), back.strokes[0].points[0][0]), ("erste Fassung", 1, 1.));
    assert!(back.layout.items.iter().any(|item| item.kind == Kind::File && back.asset(&vault, &item.src).is_file()));
    let folder = split(&back.layout.items.iter().find(|item| item.kind == Kind::File).unwrap().src).0;
    assert_eq!(names(&vault, &join("Uni", folder)).len(), 2);
}
