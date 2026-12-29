use super::*;
use vibenote_core::page::Page;
use vibenote_core::vault::Vault;

const SOURCE: &str = r##"{"type":"excalidraw","elements":[
    {"type":"rectangle","x":-100,"y":-50,"width":200,"height":100,"strokeColor":"#e03131","backgroundColor":"#ffc9c9","fillStyle":"hachure","strokeWidth":2},
    {"type":"text","x":-60,"y":-20,"width":120,"height":25,"text":"Hallo\nWelt","fontSize":28},
    {"type":"freedraw","x":10,"y":100,"points":[[0,0],[5,5],[9,20]],"pressures":[0.2,0.4,0.9],"strokeColor":"#1e1e1e","strokeWidth":1},
    {"type":"arrow","x":100,"y":0,"points":[[0,0],[50,10],[100,0]],"strokeColor":"#1971c2","endArrowhead":"arrow","roundness":{"type":2}},
    {"type":"image","x":300,"y":0,"width":80,"height":60,"fileId":"f1"},
    {"type":"ellipse","x":900,"y":900,"width":10,"height":10,"isDeleted":true}],
    "files":{"f1":{"mimeType":"image/png","dataURL":"data:image/png;base64,aGFsbG8="}}}"##;

fn page(drawing: &Drawing) -> (tempfile::TempDir, Page) {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::create(folder.path(), "N").unwrap();
    write(drawing, folder.path(), "Skizze", &|_| None).unwrap();
    let path = vault.recast("Skizze").unwrap();
    let page = Page::load(&vault, &path).unwrap();
    (folder, page)
}

#[test]
fn turns_a_drawing_into_a_page() {
    let (_keep, page) = page(&read(SOURCE).unwrap());
    let kinds: Vec<Kind> = page.layout.items.iter().map(|item| item.kind).collect();
    assert_eq!(kinds, [Kind::Text, Kind::Text, Kind::Image, Kind::Ink]);
    assert_eq!(&*page.texts["b1"], "## Hallo\n## Welt");
    assert_eq!((page.layout.items[1].x, page.layout.items[1].y), (40., 30.));
    let rect = page.strokes.iter().find(|stroke| stroke.shape == Some(Shape::Rect)).unwrap();
    assert_eq!((rect.color.as_str(), rect.points[2]), ("#e03131", [200., 100., 0.5]));
    let hand = page.strokes.iter().find(|stroke| stroke.shape.is_none()).unwrap();
    assert_eq!((hand.color.as_str(), hand.points[2]), ("auto", [119., 170., 0.9]));
    assert!(page.strokes.iter().filter(|stroke| stroke.color == "#ffc9c9").count() > 5);
    assert_eq!(page.strokes.iter().filter(|stroke| stroke.color == "#1971c2").count(), 2);
}

#[test]
fn reads_the_files_of_the_obsidian_plugin() {
    let id = "a".repeat(40);
    let text = format!(
        "---\n\nexcalidraw-plugin: parsed\ntags: [excalidraw]\n\n---\n==⚠  Switch to EXCALIDRAW VIEW in the MORE OPTIONS menu of this document. ⚠==\n\nMeine Notiz\n\n# Excalidraw Data\n\n## Text Elements\nHallo ^abc\n\n## Embedded Files\n{id}: [[foto.png]]\n\n%%\n## Drawing\n```json\n{SOURCE}\n```\n%%"
    );
    let drawing = read(&text).unwrap();
    assert_eq!((drawing.note.as_str(), drawing.elements.len()), ("Meine Notiz", 6));
    assert_eq!(drawing.links[&id], "foto.png");
    let packed = "```compressed-json\nN4IgLgngDgpiBcIYA8DGBDANgSwCYCd0B3EAGiUxgFsYA7MAZwQG1RJYFwUwyvkfEAcXwA3gPswABICTCSYFPTQDTmk9CtVr1GzSAC\n\n+AXW1A\n```\n%%";
    assert_eq!(read(packed).unwrap().elements.len(), 1);
    assert!(read("nichts").is_err());
}
