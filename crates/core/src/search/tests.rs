use super::when::days;
use super::*;
use crate::index::{Index, Note, Part};
use crate::vault::{Form, title};
use jiff::civil::date;

fn index(pages: &[(&str, &str)]) -> Index {
    let mut index = Index::default();
    for (path, text) in pages {
        let parts = vec![Part { src: String::new(), text: text.to_string() }];
        index.notes.insert(path.to_string(), Arc::new(Note::new(path, title(path), Form::Doc, parts, 0)));
    }
    index
}

fn book() -> Index {
    index(&[
        ("Uni/Mathe.md", "Die **Kettenregel** ist toll #schule/mathe\n\n$$\nx^2\n$$\n\nZweite Zeile mit Größe und Regel"),
        ("Uni/Bio.md", "Zellen #schule\n- [ ] lernen\n- [x] lesen\n\n![[Zelle.png]]"),
        ("Kette.md", "Schmuck aus Gold"),
    ])
}

fn names(index: &Index, query: &str) -> Vec<String> {
    search(index, &Papers::new(), query, 9).hits.into_iter().map(|hit| hit.title).collect()
}

#[test]
fn searches_with_filters() {
    let index = book();
    let names = |query: &str| names(&index, query);
    assert_eq!(names("kette"), ["Kette", "Mathe"]);
    assert_eq!(names("kette -schmuck"), ["Mathe"]);
    assert_eq!(names("#schule"), ["Bio", "Mathe"]);
    assert_eq!(names("ordner:uni ist:offen"), ["Bio"]);
    assert_eq!(names("\"regel ist\""), ["Mathe"]);
    assert_eq!(names("schmuck OR zellen"), ["Bio", "Kette"]);
    assert_eq!(names("hat:bild"), ["Bio"]);
    assert_eq!(names("has:formula"), ["Mathe"]);
    assert_eq!(names("titel:kette"), ["Kette"]);
    assert_eq!(names("zeile:\"zweite regel\""), ["Mathe"]);
    assert!(names("zeile:\"toll regel zweite\"").is_empty());
    assert_eq!(names("/gr..e/"), ["Mathe"]);
    assert!(names("tag:").is_empty() && names("-kette").is_empty() && names("/(/").is_empty());
}

#[test]
fn forgives_umlauts_and_typos() {
    let index = book();
    assert_eq!(names(&index, "grosse"), ["Mathe"]);
    assert_eq!(names(&index, "groesse"), ["Mathe"]);
    let found = search(&index, &Papers::new(), "ketenregel", 9);
    assert_eq!(found.near, [("ketenregel".into(), "kettenregel".into())]);
    assert_eq!(found.hits[0].title, "Mathe");
    assert_eq!(names(&index, "shcmuck"), ["Kette"]);
    assert!(names(&index, "xylophon").is_empty());
}

#[test]
fn marks_the_spots() {
    let index = book();
    let hit = &search(&index, &Papers::new(), "regel", 9).hits[0];
    let marked = |line: &Shown| line.marks.iter().map(|mark| line.text[mark.clone()].to_string()).collect::<Vec<_>>();
    assert_eq!(hit.lines.iter().map(marked).collect::<Vec<_>>(), [["regel"], ["Regel"]]);
    let text = &index.notes["Uni/Mathe.md"].parts[0].text;
    assert!(text[hit.lines[1].offset..].starts_with("Zweite Zeile"));
    let line = &search(&index, &Papers::new(), "grosse", 9).hits[0].lines[0];
    assert_eq!(marked(line), ["Größe"]);
}

#[test]
fn looks_into_files() {
    let paper = Paper { body: Body::of("Seite eins\nPhotosynthese in Pflanzen"), ..Paper::default() };
    let papers = Papers::from([("Uni/Referat.docx".to_string(), Arc::new(paper))]);
    let found = search(&book(), &papers, "photosynthese", 9);
    assert!(found.hits[0].file && found.hits[0].lines[0].text == "Photosynthese in Pflanzen");
    assert_eq!(search(&book(), &papers, "referat", 9).hits[0].title, "Referat.docx");
}

#[test]
fn reads_days() {
    let today = date(2026, 12, 29);
    let day = |day: i8| date(2026, 12, day);
    assert_eq!(days("heute", today), Some((today, today)));
    assert_eq!(days("7d", today), Some((day(22), today)));
    assert_eq!(days("2026-12", today), Some((day(1), day(31))));
    assert_eq!(days("24.12.2026", today), Some((day(24), day(24))));
    assert_eq!(days("24.12.", today), Some((day(24), day(24))));
    assert_eq!(days("2026-12-01..5.12.26", today), Some((day(1), day(5))));
    assert_eq!(days(">2026-12-24", today).map(|days| days.0), Some(day(24)));
    assert!(days("quatsch", today).is_none() && days("2026-13", today).is_none());
}
