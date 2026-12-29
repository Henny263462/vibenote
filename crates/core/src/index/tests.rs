use super::*;
use crate::files;
use crate::page::Page;

fn vault(pages: &[(&str, &str)]) -> (tempfile::TempDir, Vault, Index) {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in pages {
        files::write(&folder.path().join(path), text.as_bytes()).unwrap();
    }
    let vault = Vault::open(folder.path()).unwrap();
    let index = Index::build(&vault, &vault.tree(), &Index::default());
    (folder, vault, index)
}

#[test]
fn learns_links_tags_and_tasks() {
    let text = "---\ntags: [schule, mathe]\naliases:\n  - Ableiten\n---\n# Kopf\n- [ ] üben #wichtig\n- [x] lesen\n```\n#kein [[Link]]\n```\n[[B]]";
    let (_keep, _, index) = vault(&[("A.md", text), ("B.md", "siehe [[ableiten]]")]);
    let note = &index.notes["A.md"];
    assert_eq!(note.tags, ["schule", "mathe", "wichtig"]);
    assert_eq!(note.links, ["B"]);
    assert_eq!(note.titles[0].text, "Kopf");
    assert_eq!(note.todos.iter().map(|todo| todo.done).collect::<Vec<_>>(), [false, true]);
    assert_eq!(index.resolve("Ableiten", "B.md").unwrap().path, "A.md");
    assert_eq!(index.mentions("A.md").len(), 1);
}

#[test]
fn finds_the_nearest_page() {
    let (_keep, _, index) = vault(&[("Uni/Plan.md", ""), ("Privat/Plan.md", ""), ("Privat/Start.md", "")]);
    assert_eq!(index.resolve("plan", "Privat/Start.md").unwrap().path, "Privat/Plan.md");
    assert_eq!(index.resolve("Uni/Plan#Montag", "Privat/Start.md").unwrap().path, "Uni/Plan.md");
    assert_eq!(index.name_for("Uni/Plan.md"), "Uni/Plan");
    assert!(index.resolve("Gibt es nicht", "").is_none());
}

#[test]
fn renaming_keeps_links_alive() {
    let (_keep, vault, before) = vault(&[("Alt.md", "[[Alt#x]]"), ("B.md", "[[alt|dort]] ![[Alt]] [[Andere]]"), ("Andere.md", "")]);
    let new = vault.rename("Alt.md", "Neu").unwrap();
    let after = Index::build(&vault, &vault.tree(), &before);
    assert_eq!(relink(&vault, &before, &after, &[("Alt.md".into(), new)]).unwrap(), 2);
    assert_eq!(files::read_text(&vault.at("B.md")).unwrap(), "[[Neu|dort]] ![[Neu]] [[Andere]]");
    assert_eq!(files::read_text(&vault.at("Neu.md")).unwrap(), "[[Neu#x]]");
}

#[test]
fn searches_with_filters() {
    let pages =
        [("Uni/Mathe.md", "Die **Kettenregel** ist toll #schule/mathe"), ("Uni/Bio.md", "Zellen #schule\n- [ ] lernen"), ("Kette.md", "Schmuck")];
    let (_keep, _, index) = vault(&pages);
    let names = |query: &str| index.search(query, 9).into_iter().map(|hit| hit.title).collect::<Vec<_>>();
    assert_eq!(names("kette"), ["Kette", "Mathe"]);
    assert_eq!(names("kette -schmuck"), ["Mathe"]);
    assert_eq!(names("#schule"), ["Bio", "Mathe"]);
    assert_eq!(names("ordner:uni ist:offen"), ["Bio"]);
    assert_eq!(names("\"regel ist\""), ["Mathe"]);
    let hit = &index.search("kettenregel", 1)[0];
    assert_eq!(&hit.line[hit.marks[0].clone()], "Kettenregel");
}

#[test]
fn guesses_names_from_few_letters() {
    let score = |query, name| fuzzy(query, name).map(|(score, _)| score);
    assert!(score("mk", "Mathe Klausur") > score("mk", "Amerika"));
    assert!(score("üb", "Übung").is_some() && score("xyz", "Übung").is_none());
}

#[test]
fn rereads_only_what_changed() {
    let (_keep, vault, index) = vault(&[("A.md", "a"), ("B.md", "b")]);
    files::write(&vault.at("B.md"), b"b neu").unwrap();
    let next = Index::build(&vault, &vault.tree(), &index);
    assert!(Arc::ptr_eq(&next.notes["A.md"], &index.notes["A.md"]));
    assert_eq!(next.notes["B.md"].plain, "b neu\n");
}

#[test]
fn the_graph_comes_to_rest() {
    let (_keep, _, index) = vault(&[("A.md", "[[B]] [[B]]"), ("B.md", "[[A]]"), ("C.md", "")]);
    let mut graph = Graph::new(&index, &Graph::default());
    assert_eq!(graph.edges, [(0, 1)]);
    while graph.step() {}
    let far = |a: usize, b: usize| (graph.dots[a].at[0] - graph.dots[b].at[0]).hypot(graph.dots[a].at[1] - graph.dots[b].at[1]);
    assert!(far(0, 1) > 40. && far(0, 1) < 200. && far(0, 2) > 40.);
    assert!(graph.dots.iter().all(|dot| dot.at.iter().all(|place| place.is_finite())));
}

#[test]
fn moving_a_folder_keeps_links_and_newer_text() {
    let (_keep, vault, before) = vault(&[("Uni/Plan.md", "[[Uni/Bio]]"), ("Uni/Bio.md", ""), ("Privat/Plan.md", ""), ("B.md", "[[Uni/Plan]]")]);
    files::write(&vault.at("B.md"), b"[[Uni/Plan]] neu").unwrap();
    let new = vault.rename("Uni", "Studium").unwrap();
    let moved = [("Uni".to_string(), new), ("Studium/Bio.md".to_string(), vault.rename("Studium/Bio.md", "Biologie").unwrap())];
    let after = Index::build(&vault, &vault.tree(), &before);
    relink(&vault, &before, &after, &moved).unwrap();
    assert_eq!(files::read_text(&vault.at("B.md")).unwrap(), "[[Studium/Plan]] neu");
    assert_eq!(files::read_text(&vault.at("Studium/Plan.md")).unwrap(), "[[Biologie]]");
    assert!(!vault.at("Uni").exists());
}

#[test]
fn finds_attachments_anywhere_by_name() {
    let (_keep, vault, index) =
        vault(&[("Mathe/A.md", "![[foto.png]]"), ("Mathe/Anhang/foto.png", "nah"), ("Anhang/foto.png", "fern"), ("Anhang/ein bild.png", "x")]);
    let page = Page::load(&vault, "Mathe/A.md").unwrap();
    let read = |name: &str| files::read_text(&index.asset(&vault, &page, name)).ok();
    assert_eq!(read("foto.png").as_deref(), Some("nah"));
    assert_eq!(read("Anhang/foto.png").as_deref(), Some("nah"));
    assert_eq!(read("../Anhang/foto.png").as_deref(), Some("fern"));
    assert_eq!(read("EIN%20Bild.png").as_deref(), Some("x"));
    assert_eq!(read("fehlt.png"), None);
}
