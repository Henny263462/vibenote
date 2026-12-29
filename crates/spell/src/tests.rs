use crate::hunspell::Book;
use crate::shelf::{files, have, keep};
use crate::{Checker, Kind, Wish, best};

const RULES: &str = "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\nSFX S Y 1\nSFX S 0 s .\n";
const WORDS: &str = "9\nthe\ngreen\nhouse/S\nis\nbig\nand\nwe\nlike\nit\n";
const OTHER: &str = "10\ndas\nHaus\nist\ngrün\nund\ngroß\nwir\nmögen\nes\nz.B.\n";

fn shelf() -> (tempfile::TempDir, Checker) {
    let folder = tempfile::tempdir().unwrap();
    for (code, words) in [("en-XA", WORDS), ("de-XA", OTHER)] {
        let [rules, list] = files(folder.path(), code);
        std::fs::write(rules, RULES).unwrap();
        std::fs::write(list, words).unwrap();
    }
    let checker = Checker::new(folder.path().into());
    (folder, checker)
}

fn wish() -> Wish {
    Wish { languages: vec!["de-XA".into(), "en-XA".into()], ..Wish::default() }
}

fn found(checker: &mut Checker, text: &str, wish: &Wish) -> Vec<(String, String)> {
    let flaws = checker.look(text, wish).into_iter().filter(|flaw| flaw.kind == Kind::Word);
    flaws.map(|flaw| (text[flaw.range].to_string(), flaw.language)).collect()
}

#[test]
fn finds_the_language_of_a_paragraph() {
    let (_folder, mut checker) = shelf();
    let wish = wish();
    assert_eq!(found(&mut checker, "das Haus ist grün und groß", &wish), []);
    assert_eq!(found(&mut checker, "the houses is grean and big", &wish), [("grean".into(), "en-XA".into())]);
    assert_eq!(found(&mut checker, "das Haus ist grühn und groß", &wish), [("grühn".into(), "de-XA".into())]);
    assert_eq!(found(&mut checker, "the house – das Haus", &wish), []);
    assert_eq!(found(&mut checker, "gallia est omnis divisa", &wish), []);
    assert_eq!(checker.suggest("en-XA", "grean"), ["green"]);
}

#[test]
fn accepts_own_words_and_parts() {
    let (_folder, mut checker) = shelf();
    let mut wish = wish();
    assert_eq!(found(&mut checker, "das Haus-Haus ist es", &wish), []);
    assert_eq!(found(&mut checker, "es ist z.B. groß", &wish), []);
    assert_eq!(found(&mut checker, "wir mögen Vibe und es", &wish).len(), 1);
    wish.own.insert("Vibe".into());
    assert_eq!(found(&mut checker, "wir mögen Vibe und es", &wish), []);
    wish.rules.words = false;
    assert_eq!(found(&mut checker, "wir xyzq und es", &wish), []);
}

#[test]
fn reads_old_encodings() {
    let rules = b"SET ISO8859-1\n";
    let words = b"2\ngr\xfcn\nHaus\n";
    let book = Book::read(rules, words).unwrap();
    assert!(book.knows("grün") && !book.knows("grun"));
}

#[test]
fn keeps_only_books_it_can_read() {
    let folder = tempfile::tempdir().unwrap();
    let loaded = ["a", "b"].map(|name| folder.path().join(name));
    std::fs::write(&loaded[0], RULES).unwrap();
    std::fs::write(&loaded[1], WORDS).unwrap();
    keep(folder.path(), "en-US", &loaded).unwrap();
    assert!(have(folder.path(), "en-US") && !have(folder.path(), "de-DE"));
    assert_eq!(Checker::new(folder.path().into()).loaded(), ["en-US"]);
}

#[test]
fn picks_the_nearest_language() {
    let codes = ["en-US", "de-AT", "de-DE", "fr-FR"];
    assert_eq!(best(codes.into_iter(), "fr"), Some("fr-FR"));
    assert_eq!(best(codes.into_iter(), "de-at"), Some("de-AT"));
    assert_eq!(best(codes.into_iter(), "it"), None);
}

#[test]
#[ignore]
fn reads_every_real_book() {
    let folder = std::path::PathBuf::from(std::env::var("BOOKS").unwrap());
    let mut checker = Checker::new(folder.clone());
    println!("windows: {:?}", checker.windows());
    for listed in crate::LIST {
        let start = std::time::Instant::now();
        let [rules, words] = files(&folder, listed.code);
        let book = match Book::open(&rules, &words) {
            Ok(book) => book,
            Err(error) => {
                println!("{} fails: {error}", listed.code);
                continue;
            }
        };
        println!("{} {} ms", listed.code, start.elapsed().as_millis());
        for word in ["haus", "Kurvendiskussion", "Klassenfahrtkasse", "house", "maison", "casa"] {
            print!("{word}={} ", book.knows(word));
        }
        let start = std::time::Instant::now();
        println!("{:?} {} ms", book.suggest("hüngrig"), start.elapsed().as_millis());
    }
    let wish = Wish { languages: vec!["de-DE".into(), "en-US".into()], ..Wish::default() };
    for text in [
        "Die Fotosynthesse ist z.B. für Pflanzen wichtig, bzw. nötig. das ist klar.",
        "I realy like the green house and it's big.",
        "to eat – essen",
        "Geht's dir gut? Ich hab's gewust, die Mathe-Hausaufgabe war schwer.",
        "Der Meeting war gut",
    ] {
        let start = std::time::Instant::now();
        let flaws = checker.look(text, &wish);
        println!(
            "{text}\n  {:?} {} ms",
            flaws.iter().map(|flaw| (&text[flaw.range.clone()], flaw.kind, &flaw.language)).collect::<Vec<_>>(),
            start.elapsed().as_millis()
        );
    }
}
