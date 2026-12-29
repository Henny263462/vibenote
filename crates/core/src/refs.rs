use crate::names::decoded;

pub fn swap(text: &str, mut new: impl FnMut(&str, bool) -> Option<String>) -> Option<String> {
    let (mut out, mut at, mut changed) = (String::with_capacity(text.len()), 0, false);
    while let Some(open) = [text[at..].find("[["), text[at..].find("](")].into_iter().flatten().min().map(|index| at + index + 2) {
        let wiki = text[..open].ends_with("[[");
        let row = text[open..].find('\n').map_or(text.len(), |index| open + index);
        out.push_str(&text[at..open]);
        at = open;
        let Some(close) = text[open..row].find(if wiki { "]]" } else { ")" }).map(|index| open + index) else { continue };
        let inner = &text[open..close];
        let end = inner.find(if wiki { ['|', '#'] } else { ['"', '#'] }).unwrap_or(inner.len());
        let target = inner[..end].trim();
        if target.is_empty() || target.contains("://") {
            continue;
        }
        let bare = if wiki { target.to_string() } else { decoded(target.trim_start_matches('<').trim_end_matches('>')) };
        if let Some(found) = new(&bare, wiki) {
            out.push_str(&if wiki { found } else { encoded(&found) });
            if !wiki && inner[end..].starts_with('"') {
                out.push(' ');
            }
            at = open + end;
            changed = true;
        }
    }
    out.push_str(&text[at..]);
    changed.then_some(out)
}

fn encoded(path: &str) -> String {
    path.replace('%', "%25").replace(' ', "%20").replace('(', "%28").replace(')', "%29")
}
