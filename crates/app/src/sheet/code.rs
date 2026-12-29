use crate::theme::Colors;
use gpui::{Hsla, TextRun};

const WORDS: &[&str] = &[
    "abstract",
    "and",
    "as",
    "async",
    "await",
    "bool",
    "boolean",
    "break",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "crate",
    "def",
    "default",
    "defer",
    "del",
    "do",
    "double",
    "echo",
    "elif",
    "else",
    "end",
    "enum",
    "except",
    "export",
    "extends",
    "extern",
    "false",
    "final",
    "finally",
    "float",
    "fn",
    "for",
    "from",
    "func",
    "function",
    "go",
    "if",
    "impl",
    "implements",
    "import",
    "in",
    "include",
    "int",
    "interface",
    "is",
    "lambda",
    "let",
    "local",
    "long",
    "loop",
    "match",
    "mod",
    "mut",
    "namespace",
    "new",
    "nil",
    "not",
    "null",
    "None",
    "or",
    "package",
    "pass",
    "private",
    "protected",
    "pub",
    "public",
    "raise",
    "readonly",
    "ref",
    "return",
    "select",
    "self",
    "Self",
    "static",
    "str",
    "string",
    "struct",
    "super",
    "switch",
    "template",
    "then",
    "this",
    "throw",
    "trait",
    "true",
    "True",
    "False",
    "try",
    "type",
    "typeof",
    "undefined",
    "union",
    "unsafe",
    "use",
    "using",
    "val",
    "var",
    "void",
    "where",
    "while",
    "with",
    "yield",
    "SELECT",
    "FROM",
    "WHERE",
    "INSERT",
    "UPDATE",
    "DELETE",
    "JOIN",
    "ORDER",
    "GROUP",
    "BY",
    "CREATE",
    "TABLE",
];

pub fn color(text: &str, runs: &mut Vec<TextRun>, c: &Colors) {
    let Some(base) = runs.first().cloned() else { return };
    runs.clear();
    let mut push = |len: usize, color: Hsla| {
        if len == 0 {
            return;
        }
        match runs.last_mut() {
            Some(last) if last.color == color => last.len += len,
            _ => runs.push(TextRun { len, color, ..base.clone() }),
        }
    };
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let Some(letter) = rest.chars().next() else { break };
        let lead = text[..at].trim().is_empty();
        let comment =
            rest.starts_with("//") || (letter == '#' && (lead || text[..at].ends_with(' '))) || rest.starts_with("-- ") || rest.starts_with("/*");
        let (long, color): (usize, Hsla) = if comment {
            (rest.len(), c.low.into())
        } else if matches!(letter, '"' | '\'' | '`') {
            let mut skip = false;
            let close = rest[1..].char_indices().find(|(_, next)| {
                let ends = !skip && *next == letter;
                skip = !skip && *next == '\\';
                ends
            });
            match close {
                Some((index, _)) => (index + 2, c.string.into()),
                None => (1, base.color),
            }
        } else if letter.is_ascii_digit() {
            (rest.find(|next: char| !next.is_ascii_alphanumeric() && next != '.' && next != '_').unwrap_or(rest.len()), c.number.into())
        } else if letter.is_alphabetic() || letter == '_' {
            let long = rest.find(|next: char| !next.is_alphanumeric() && next != '_').unwrap_or(rest.len());
            let (word, calls) = (&rest[..long], rest[long..].starts_with(['(', '!']));
            let color = if WORDS.contains(&word) {
                c.word.into()
            } else if calls {
                c.call.into()
            } else {
                base.color
            };
            (long, color)
        } else {
            (letter.len_utf8(), base.color)
        };
        push(long, color);
        at += long;
    }
}
