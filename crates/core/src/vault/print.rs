use super::Vault;
use anyhow::Result;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Print {
    pub font: Option<String>,
    pub size: Option<f32>,
}

const SIZES: std::ops::RangeInclusive<f64> = 0.5..=3.;

impl Vault {
    pub fn print(&self) -> Print {
        let rest = self.book().rest;
        let font = rest.get("font").and_then(Value::as_str).map(str::trim).filter(|font| !font.is_empty());
        let size = rest.get("size").and_then(Value::as_f64).filter(|size| SIZES.contains(size));
        Print { font: font.map(String::from), size: size.map(|size| size as f32) }
    }

    pub fn set_print(&self, print: &Print) -> Result<()> {
        let mut book = self.book();
        let size = print.size.map(|size| Value::from((f64::from(size) * 100.).round() / 100.));
        for (key, value) in [("font", print.font.clone().map(Value::from)), ("size", size)] {
            match value {
                Some(value) => drop(book.rest.insert(key.into(), value)),
                None => drop(book.rest.remove(key)),
            }
        }
        self.keep_book(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_font_of_a_notebook() {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::create(folder.path(), "Uni").unwrap();
        assert_eq!(vault.print(), Print::default());
        let print = Print { font: Some("Georgia".into()), size: Some(1.12) };
        vault.set_print(&print).unwrap();
        assert_eq!((vault.print(), vault.name()), (print, "Uni".into()));
        vault.set_print(&Print::default()).unwrap();
        assert!(!std::fs::read_to_string(folder.path().join("notebook.json")).unwrap().contains("font"));
    }
}
