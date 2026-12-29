use std::fmt;

const FRONT: &str = "vibenote://open?";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub book: String,
    pub page: String,
    pub src: String,
    pub at: usize,
    pub text: String,
}

fn escape(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

fn plain(text: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let pair = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

impl fmt::Display for Link {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        let [book, page, src, text] = [&self.book, &self.page, &self.src, &self.text].map(|part| escape(part));
        write!(to, "{FRONT}book={book}&page={page}&src={src}&at={}&text={text}", self.at)
    }
}

impl Link {
    pub fn read(text: &str) -> Option<Self> {
        let mut link = Self::default();
        for part in text.strip_prefix(FRONT)?.split('&') {
            let (name, value) = part.split_once('=')?;
            let value = plain(value)?;
            match name {
                "book" => link.book = value,
                "page" => link.page = value,
                "src" => link.src = value,
                "at" => link.at = value.parse().ok()?,
                "text" => link.text = value,
                _ => {}
            }
        }
        (!link.book.is_empty()).then_some(link)
    }
}

#[test]
fn survives_a_round() {
    let link =
        Link { book: r"C:\Büro & Co\100%".into(), page: "Uni/Übung #1.md".into(), src: String::new(), at: 42, text: "a=b & <c> \"d\"".into() };
    let text = link.to_string();
    assert!(text.is_ascii() && !text.contains(['<', '"', ' ']));
    assert_eq!(Link::read(&text), Some(link));
    for bad in ["", "vibenote://open?", "vibenote://open?page=a", "vibenote://open?book=%4", "vibenote://run?book=a", "http://a?book=b"] {
        assert_eq!(Link::read(bad), None);
    }
}
