use super::*;
use crate::index::Index;
use crate::model::Paper;

const SOURCE: &str = "---\ntags: [uni]\ncreated: 2026-12-29T10:00:00+01:00\npaper: grid\n---\n# Ableitungen\n\nText\n\n<div id=\"b1\" style=\"left: 760px; top: 40px; width: 320px\">\n\nMerke:\n\n- [ ] üben\n\n</div>\n\n<div id=\"b2\" class=\"locked\" style=\"left: 0px; top: 200.5px; width: 300px; height: 200px\">\n\n![](Anh%C3%A4nge/Mein%20Bild.png)\n\n</div>\n";

fn vault(files: &[(&str, &str)]) -> (tempfile::TempDir, Vault) {
    let folder = tempfile::tempdir().unwrap();
    for (name, text) in files {
        files::write(&folder.path().join(name), text.as_bytes()).unwrap();
    }
    let vault = Vault::open(folder.path()).unwrap();
    (folder, vault)
}

fn stroke(id: &str, x: f32) -> Arc<Stroke> {
    let points = vec![[x, 2., 0.5], [x + 30., 4.25, 0.75]];
    Arc::new(Stroke { id: id.into(), color: "auto".into(), width: 2., points, ..Stroke::default() })
}

#[test]
fn reads_and_writes_the_same_file() {
    let (_keep, vault) = vault(&[("A.md", SOURCE)]);
    let mut page = Page::load(&vault, "A.md").unwrap();
    assert_eq!(&*page.texts[""], "---\ntags: [uni]\n---\n# Ableitungen\n\nText");
    assert_eq!(page.layout.background, Paper::Grid);
    assert_eq!(page.layout.created.to_string(), "2026-12-29T09:00:00Z");
    let kinds: Vec<Kind> = page.layout.items.iter().map(|item| item.kind).collect();
    assert_eq!(kinds, [Kind::Text, Kind::Text, Kind::Image]);
    assert_eq!(page.layout.items[2].src, "Anhänge/Mein Bild.png");
    assert!(page.layout.items[2].locked && !page.is_changed());
    assert_eq!(page.source(), SOURCE);
    page.item_mut("b1").unwrap().x = 500.;
    page.save(&vault).unwrap();
    assert_eq!(files::read_text(&vault.at("A.md")).unwrap(), SOURCE.replace("760px", "500px"));
    assert!(!page.is_changed());
}

#[test]
fn leaves_plain_files_as_they_are() {
    for text in [
        "",
        "a\n",
        "\n\n",
        "---\ntags: a\n---\nx",
        "<div align=\"center\">\nx\n</div>\n",
        "---\n\n---\n",
        "```\n<div style=\"left: 1px; top: 1px\">\n```\n",
    ] {
        let (_keep, vault) = vault(&[("A.md", text)]);
        let page = Page::load(&vault, "A.md").unwrap();
        let boxes = usize::from(!text.trim().is_empty());
        assert_eq!((page.layout.items.len(), page.source().as_str(), page.is_changed()), (boxes, text, false));
    }
}

#[test]
fn moves_and_drops_the_plain_text_like_any_box() {
    let (_keep, vault) = vault(&[("A.md", "Hallo")]);
    let mut page = Page::load(&vault, "A.md").unwrap();
    assert!(page.is_simple());
    page.add_text("Zwei", 10., 90.);
    let main = page.item_mut(MAIN).unwrap();
    (main.x, main.y, main.w, main.locked) = (40., 25.5, Some(300.), true);
    page.save(&vault).unwrap();
    let raw = files::read_text(&vault.at("A.md")).unwrap();
    assert!(raw.starts_with("---\nleft: 40\ntop: 25.5\nwidth: 300\nlocked: true\n---\nHallo\n"), "{raw}");
    let mut again = Page::load(&vault, "A.md").unwrap();
    assert_eq!(again.item(MAIN), page.item(MAIN));
    again.item_mut(MAIN).unwrap().locked = false;
    again.remove(MAIN);
    assert!(again.is_changed());
    again.save(&vault).unwrap();
    let raw = files::read_text(&vault.at("A.md")).unwrap();
    assert!(raw.starts_with("<div id=\"b1\" style=\"left: 10px; top: 90px\">"), "{raw}");
    assert_eq!(Page::load(&vault, "A.md").unwrap().layout.items.len(), 1);
}

#[test]
fn survives_risky_texts() {
    let risky = [
        "```\noffen",
        "</div>",
        "<div>\nx\n</div>\ny",
        "a\n</div>\n<div>",
        "\nx\n\n",
        "```\n</div>\n```",
        "<div style=\"left: 1px; top: 2px\">\n\n</div>",
    ];
    for main in risky {
        for text in risky {
            let (_keep, vault) = vault(&[("A.md", "")]);
            let mut page = Page::load(&vault, "A.md").unwrap();
            assert_eq!(page.begin([0., 0.]), MAIN);
            page.texts.insert(String::new(), main.into());
            page.add_text(text, 10., 20.);
            page.add_text("Ende", 10., 90.);
            page.save(&vault).unwrap();
            let again = Page::load(&vault, "A.md").unwrap();
            assert_eq!(again.layout.items.len(), 3, "{main:?} {text:?}");
            let bare = |text: &str| text.replace(" <", "<").replace(char::is_whitespace, "").trim_end_matches("```").to_string();
            assert_eq!(bare(&again.texts[""]), bare(main));
            assert_eq!(bare(&again.texts["b1"]), bare(text));
            assert_eq!(&*again.texts["b2"], "Ende");
            assert_eq!(again.source(), files::read_text(&vault.at("A.md")).unwrap());
        }
    }
}

#[test]
fn understands_what_agents_write() {
    let text = "Oben\n<div style='top:10;left:20'>\nBox\n</div>\nMitte\n\n<div style=\"left: 5px; top: 6px; color: red\" data-x=\"1\">\n![[Plan.pdf#page=3]]\n</div>\nUnten";
    let (_keep, vault) = vault(&[("A.md", text)]);
    let page = Page::load(&vault, "A.md").unwrap();
    assert_eq!(&*page.texts[""], "Oben\n\nMitte\n\nUnten");
    assert_eq!(&*page.texts["b1"], "Box");
    let pdf = &page.layout.items[2];
    assert_eq!((pdf.kind, pdf.src.as_str(), pdf.page), (Kind::Pdf, "Plan.pdf", Some(3)));
    assert!(page.source().contains("style=\"left: 5px; top: 6px; color: red\" data-x=\"1\">"));
}

#[test]
fn keeps_drawings_in_an_svg() {
    let (_keep, vault) = vault(&[("Uni/A.md", "Text")]);
    let mut page = Page::load(&vault, "Uni/A.md").unwrap();
    page.strokes = Arc::new(vec![stroke("a", 1.), stroke("b", 50.)]);
    page.save(&vault).unwrap();
    let src = page.disk.inks[0].clone();
    let again = Page::load(&vault, "Uni/A.md").unwrap();
    assert_eq!(again.strokes, page.strokes);
    assert_eq!(again.layout.items, page.layout.items);
    let file = vault.at(&format!("Uni/{src}"));
    let own = "<circle r=\"3\"/>\n</svg>";
    files::write(&file, files::read_text(&file).unwrap().replace("</svg>", own).as_bytes()).unwrap();
    files::write(&vault.at("Uni/A.md"), again.source().replace("left: -1px", "left: 9px").as_bytes()).unwrap();
    let mut moved = Page::load(&vault, "Uni/A.md").unwrap();
    assert_eq!((moved.strokes[0].points[0][0], moved.item("ink").unwrap().x), (1., -1.));
    moved.strokes = Arc::new(vec![stroke("c", 1.)]);
    moved.save(&vault).unwrap();
    assert!(files::read_text(&file).unwrap().contains("<circle r=\"3\"/>"));
    moved.strokes = Arc::default();
    moved.save(&vault).unwrap();
    assert_eq!(Page::load(&vault, "Uni/A.md").unwrap().strokes.len(), 0);
}

#[test]
fn copies_and_moves_take_their_files_along() {
    let (_keep, vault) = vault(&[("Uni/A.md", "![[Anhänge/x.png]] und ![b](Anh%C3%A4nge/x.png)"), ("Uni/Anhänge/x.png", "x"), ("Schule/B.md", "")]);
    let mut page = Page::load(&vault, "Uni/A.md").unwrap();
    page.strokes = Arc::new(vec![stroke("a", 1.)]);
    page.save(&vault).unwrap();
    let copy = Page::load(&vault, &vault.duplicate("Uni/A.md").unwrap()).unwrap();
    assert_eq!(copy.strokes, page.strokes);
    assert_ne!(copy.disk.inks, page.disk.inks);
    vault.place("Uni/A.md", "Schule", None).unwrap();
    let moved = Page::load(&vault, "Schule/A.md").unwrap();
    assert_eq!(&*moved.texts[""], "![[Uni/Anhänge/x.png]] und ![b](../Uni/Anhänge/x.png)");
    assert_eq!(moved.strokes, page.strokes);
    assert!(moved.asset(&vault, "../Uni/Anhänge/x.png").is_file());
}

#[test]
fn turns_a_folder_page_into_one_file() {
    let (_keep, vault) = vault(&[("Links.md", "[[Alt]]")]);
    let path = vault.new_page("", "Alt", Form::Board, None, false).unwrap();
    let mut board = Page::load(&vault, &path).unwrap();
    let src = board.store_asset(&vault, "bild.png", b"x").unwrap();
    board.add_text("# Alt\n\n![[assets/bild.png]]", 10., 20.);
    board.add_text("Rand", 600., 20.);
    board.layout.items.push(Item::new(Kind::Image, src, 700., 400.));
    board.strokes = Arc::new(vec![stroke("a", 11.)]);
    board.layout.background = Paper::Dots;
    board.save(&vault).unwrap();
    let path = vault.convert(&path).unwrap();
    assert_eq!(path, "Alt.md");
    let page = Page::load(&vault, &path).unwrap();
    assert!(page.texts[""].starts_with("# Alt\n\n![["));
    assert_eq!((page.layout.items.len(), page.strokes[0].points[0][0], page.layout.background), (4, 1., Paper::Dots));
    assert!(page.asset(&vault, &page.layout.items[1].src).is_file());
    assert!(vault.private("replaced").join("Alt/layout.json").is_file());
    let index = Index::build(&vault, &vault.tree(), &Index::default());
    assert_eq!(index.resolve("Alt", "Links.md").unwrap().path, "Alt.md");
    assert!(index.notes["Alt.md"].parts.iter().any(|part| part.src == "b2" && part.text == "Rand"));
}

#[test]
fn history_follows_a_new_name() {
    let (_keep, vault) = vault(&[("A.md", "alt")]);
    let mut page = Page::load(&vault, "A.md").unwrap();
    page.texts.insert(String::new(), "neu".into());
    page.remember(&vault).unwrap();
    page.save(&vault).unwrap();
    let mut page = Page::load(&vault, &vault.rename("A.md", "B").unwrap()).unwrap();
    let versions = page.versions(&vault);
    page.return_to(&versions[0]).unwrap();
    assert_eq!(&*page.texts[""], "alt");
}

#[test]
fn keeps_the_language_of_a_page() {
    let (_keep, vault) = vault(&[("A.md", "Hallo"), ("B.md", "---\nlang: Klingon 1\n---\nHallo")]);
    let mut page = Page::load(&vault, "A.md").unwrap();
    assert_eq!(page.language(), None);
    page.speak(Some("en-US"));
    assert!(page.is_changed());
    page.save(&vault).unwrap();
    assert!(files::read_text(&vault.at("A.md")).unwrap().contains("lang: en-US\n"));
    let mut page = Page::load(&vault, "A.md").unwrap();
    assert_eq!((page.language(), &*page.texts[""]), (Some("en-US"), "Hallo"));
    page.speak(None);
    page.save(&vault).unwrap();
    assert!(!files::read_text(&vault.at("A.md")).unwrap().contains("lang"));
    let other = Page::load(&vault, "B.md").unwrap();
    assert_eq!(other.language(), None);
    assert!(other.texts[""].contains("lang: Klingon 1"));
}

#[test]
fn two_drawings_become_one() {
    let (_keep, vault) = vault(&[("A.md", "Text"), ("B.md", "Text")]);
    for (name, id) in [("A.md", "a"), ("B.md", "b")] {
        let mut page = Page::load(&vault, name).unwrap();
        page.strokes = Arc::new(vec![stroke(id, 1.)]);
        page.save(&vault).unwrap();
    }
    let ink = |name: &str| files::read_text(&vault.at(name)).unwrap().split_once("<div").unwrap().1.to_string();
    files::write(&vault.at("C.md"), format!("Text\n\n<div{}\n<div{}", ink("A.md"), ink("B.md")).as_bytes()).unwrap();
    let mut page = Page::load(&vault, "C.md").unwrap();
    assert_eq!((page.strokes.len(), page.disk.inks.len()), (2, 2));
    page.strokes = Arc::new(page.strokes[..1].to_vec());
    page.save(&vault).unwrap();
    let page = Page::load(&vault, "C.md").unwrap();
    assert_eq!((page.strokes.len(), page.disk.inks.len(), page.layout.items.len()), (1, 1, 2));
}
