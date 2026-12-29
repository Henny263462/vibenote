const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

struct Bits {
    data: Vec<u8>,
    at: usize,
}

impl Bits {
    fn next(&mut self, count: u32) -> Option<u32> {
        let mut value = 0;
        for bit in 0..count {
            let six = *self.data.get(self.at / 6)?;
            value |= (((six >> (5 - self.at % 6)) & 1) as u32) << bit;
            self.at += 1;
        }
        Some(value)
    }

    fn entry(&mut self, code: u32) -> Option<Option<Vec<u16>>> {
        match code {
            0 => Some(Some(vec![self.next(8)? as u16])),
            1 => Some(Some(vec![self.next(16)? as u16])),
            _ => Some(None),
        }
    }
}

pub fn unpack(text: &str) -> Option<String> {
    let data = text.bytes().filter_map(|letter| LETTERS.iter().position(|known| *known == letter)).map(|place| place as u8).collect();
    let mut bits = Bits { data, at: 0 };
    let first = bits.next(2)?;
    let mut last = bits.entry(first)??;
    let mut words: Vec<Vec<u16>> = vec![Vec::new(), Vec::new(), Vec::new(), last.clone()];
    let mut out = last.clone();
    let (mut wide, mut left) = (3, 4u32);
    loop {
        let mut code = bits.next(wide)?;
        if code == 2 {
            return Some(String::from_utf16_lossy(&out));
        }
        if let Some(fresh) = bits.entry(code)? {
            words.push(fresh);
            code = words.len() as u32 - 1;
            left -= 1;
        }
        if left == 0 {
            left = 1 << wide;
            wide += 1;
        }
        let word = match words.get(code as usize) {
            Some(word) => word.clone(),
            None if code as usize == words.len() => [last.as_slice(), &last[..1]].concat(),
            None => return None,
        };
        out.extend(&word);
        last.push(word[0]);
        words.push(last);
        last = word;
        left -= 1;
        if left == 0 {
            left = 1 << wide;
            wide += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_known_texts() {
        let packed = "N4IgLgngDgpiBcIYA8DGBDANgSwCYCd0B3EAGiUxgFsYA7MAZwQG1RJYFwUwyvkfEAcXwA3gPswABICTCSYFPTQDTmk9CtVr1GzSAC+AXW1A";
        let text = r#"{"type":"excalidraw","elements":[{"type":"text","text":"Größe → 日本 aaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}"#;
        assert_eq!(unpack(packed).unwrap(), text);
        assert_eq!(unpack("IZA=").unwrap(), "a");
        assert_eq!(unpack("N4Ig"), None);
    }
}
