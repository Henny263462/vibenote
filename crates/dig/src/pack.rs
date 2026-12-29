use roxmltree::{Document, Node, ParsingOptions};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use zip::ZipArchive;

const LARGEST: u64 = 60_000_000;

type Pack = ZipArchive<BufReader<File>>;

pub type Rows = Vec<Vec<String>>;

pub fn text(path: &Path, ending: &str) -> Option<String> {
    let mut pack = ZipArchive::new(BufReader::new(File::open(path).ok()?)).ok()?;
    match ending {
        "docx" | "docm" | "dotx" => plain(&part(&mut pack, "word/document.xml")?),
        "pptx" | "pptm" | "ppsx" | "potx" => {
            let slides = numbered(&pack, "ppt/slides/slide");
            Some(slides.iter().filter_map(|name| plain(&part(&mut pack, name)?)).collect::<Vec<_>>().join("\n"))
        }
        "xlsx" | "xlsm" => {
            let line = |row: Vec<String>| row.into_iter().filter(|cell| !cell.is_empty()).collect::<Vec<_>>().join(" ");
            let lines = sheets(path)?.into_iter().flatten().map(line).filter(|line| !line.is_empty());
            Some(lines.map(|line| line + "\n").collect())
        }
        "odt" | "odp" | "ods" => plain(&part(&mut pack, "content.xml")?),
        _ => None,
    }
}

fn part(pack: &mut Pack, name: &str) -> Option<String> {
    let mut text = String::new();
    pack.by_name(name).ok()?.take(LARGEST).read_to_string(&mut text).ok()?;
    Some(text)
}

fn numbered(pack: &Pack, front: &str) -> Vec<String> {
    let number = |name: &str| name.strip_prefix(front)?.strip_suffix(".xml")?.parse::<u32>().ok();
    let mut names: Vec<(u32, String)> = pack.file_names().flatten().filter_map(|name| Some((number(&name)?, name.to_string()))).collect();
    names.sort();
    names.into_iter().map(|(_, name)| name).collect()
}

fn parse(xml: &str) -> Option<Document<'_>> {
    Document::parse_with_options(xml, ParsingOptions { allow_dtd: false, nodes_limit: 5_000_000, ..ParsingOptions::default() }).ok()
}

fn plain(xml: &str) -> Option<String> {
    let mut out = String::new();
    for node in parse(xml)?.descendants() {
        let open = node.parent_element().is_some_and(|parent| matches!(parent.tag_name().name(), "t" | "p" | "h" | "span" | "a"));
        match node.tag_name().name() {
            _ if node.is_text() && open => out.push_str(node.text().unwrap_or_default()),
            "p" | "h" if node.is_element() && !out.is_empty() && !out.ends_with('\n') => out.push('\n'),
            "tab" | "br" | "s" if node.is_element() => out.push(' '),
            _ => {}
        }
    }
    Some(out)
}

pub fn sheets(path: &Path) -> Option<Vec<Rows>> {
    let mut pack = ZipArchive::new(BufReader::new(File::open(path).ok()?)).ok()?;
    let words = |node: Node| node.descendants().filter(|part| part.tag_name().name() == "t").filter_map(|part| part.text()).collect::<String>();
    let shared: Vec<String> = part(&mut pack, "xl/sharedStrings.xml")
        .and_then(|xml| Some(parse(&xml)?.descendants().filter(|node| node.tag_name().name() == "si").map(words).collect()))
        .unwrap_or_default();
    let mut out = Vec::new();
    for name in numbered(&pack, "xl/worksheets/sheet") {
        let Some(xml) = part(&mut pack, &name) else { continue };
        let Some(sheet) = parse(&xml) else { continue };
        let mut rows = Rows::new();
        for row in sheet.descendants().filter(|node| node.tag_name().name() == "row") {
            let index = row.attribute("r").and_then(|index| index.parse::<usize>().ok()).map_or(rows.len(), |index| index.saturating_sub(1));
            if index > rows.len() + 1000 {
                break;
            }
            rows.resize(index.max(rows.len()), Vec::new());
            let mut line: Vec<String> = Vec::new();
            for cell in row.children().filter(|part| part.tag_name().name() == "c") {
                let value = cell.children().find(|part| part.tag_name().name() == "v").and_then(|value| value.text()).unwrap_or_default();
                let text = match cell.attribute("t") {
                    Some("s") => value.parse::<usize>().ok().and_then(|index| shared.get(index)).cloned().unwrap_or_default(),
                    Some("inlineStr") => words(cell),
                    Some("b") => if value == "1" { "TRUE" } else { "FALSE" }.into(),
                    _ => value.parse::<f64>().map_or_else(|_| value.to_string(), |number| ((number * 1e10).round() / 1e10).to_string()),
                };
                let column = cell.attribute("r").and_then(column).unwrap_or(line.len()).min(line.len() + 500);
                line.resize(column.max(line.len()), String::new());
                line.push(text);
            }
            rows.push(line);
        }
        out.push(rows);
    }
    Some(out)
}

fn column(name: &str) -> Option<usize> {
    let letters = name.bytes().take_while(u8::is_ascii_uppercase);
    letters.fold(0_usize, |sum, letter| sum * 26 + (letter - b'A') as usize + 1).checked_sub(1)
}
