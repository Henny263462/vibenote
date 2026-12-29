mod link;
mod toast;

pub use link::Link;
pub use toast::{Home, forget, sync};

use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq)]
pub struct Bell {
    pub at: i64,
    pub title: String,
    pub note: String,
    pub link: Link,
    pub snooze: bool,
}

fn short(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.len().to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

impl Bell {
    pub fn tag(&self) -> String {
        short(&[&self.at.to_string(), &self.title, &self.link.page])
    }
}

pub fn group(book: &str) -> String {
    short(&[book])
}
