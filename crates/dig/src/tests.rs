use super::*;
use std::io::Write;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn packed(name: &str, parts: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    let mut pack = ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (part, text) in parts {
        pack.start_file(*part, SimpleFileOptions::default()).unwrap();
        pack.write_all(text.as_bytes()).unwrap();
    }
    pack.finish().unwrap();
    (folder, path)
}

#[test]
fn reads_words() {
    let xml = "<w:document xmlns:w=\"w\"><w:p><w:r><w:t>Hello</w:t></w:r><w:r><w:tab/><w:t>world</w:t></w:r></w:p><w:p><w:r><w:t>Two</w:t></w:r></w:p></w:document>";
    let (_folder, path) = packed("a.docx", &[("word/document.xml", xml)]);
    assert_eq!(text(&path).as_deref(), Some("Hello world\nTwo"));
}

#[test]
fn reads_slides_in_order() {
    let slide = |text: &str| format!("<p:sld xmlns:p=\"p\" xmlns:a=\"a\"><a:p><a:r><a:t>{text}</a:t></a:r></a:p></p:sld>");
    let (_folder, path) = packed(
        "a.pptx",
        &[("ppt/slides/slide10.xml", &slide("last")), ("ppt/slides/slide2.xml", &slide("second")), ("ppt/slides/slide1.xml", &slide("first"))],
    );
    assert_eq!(text(&path).as_deref(), Some("first\nsecond\nlast"));
}

#[test]
fn reads_cells() {
    let shared = "<sst><si><t>Milk</t></si><si><r><t>Br</t></r><r><t>ead</t></r></si></sst>";
    let sheet = "<worksheet><sheetData><row><c t=\"s\"><v>0</v></c><c><v>2.5</v></c></row><row><c t=\"s\"><v>1</v></c></row></sheetData></worksheet>";
    let (_folder, path) = packed("a.xlsx", &[("xl/sharedStrings.xml", shared), ("xl/worksheets/sheet1.xml", sheet)]);
    assert_eq!(text(&path).as_deref(), Some("Milk 2.5\nBread\n"));
    let sheet = "<worksheet><row r=\"2\"><c r=\"C2\"><v>0.30000000000000004</v></c></row></worksheet>";
    let (_folder, path) = packed("b.xlsx", &[("xl/worksheets/sheet1.xml", sheet)]);
    assert_eq!(rows(&path), Some(vec![vec![], vec!["".into(), "".into(), "0.3".into()]]));
}

#[test]
fn splits_tables() {
    assert_eq!(split("a;\"b;c\";\"d\"\"e\"\r\n1,5;2\n"), [vec!["a", "b;c", "d\"e"], vec!["1,5", "2"]]);
    assert_eq!(split("a\tb\n\tc"), [["a", "b"], ["", "c"]]);
}

#[test]
fn survives_broken_files() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["a.pdf", "a.docx", "a.xlsx"] {
        let path = folder.path().join(name);
        std::fs::write(&path, b"nonsense").unwrap();
        assert_eq!(text(&path), None);
    }
    assert_eq!(sort_of("Folder.x/Plan.PPTX"), Sort::Slides);
    assert!(!is_paged("song.mp3"));
}

#[test]
#[ignore = "needs an office program and DIG_TRY with files"]
fn shows_office_files() {
    let store = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(std::env::var("DIG_TRY").unwrap()).unwrap().flatten() {
        let start = std::time::Instant::now();
        let made = shown(&entry.path(), store.path()).unwrap();
        println!("{:?} {:?} {:?}", entry.file_name(), start.elapsed(), text(&made).unwrap_or_default().chars().take(120).collect::<String>());
        assert!(shown(&entry.path(), store.path()).is_some());
    }
}
