use super::escape;
use crate::chart::fences;
use crate::diagram::{Look, draw, is_diagram};
use crate::markdown::{Block, CLOSE, Lift, Line, Piece, Target, cells, lines, pieces};

pub fn render(text: &str) -> String {
    let text = &crate::chart::without(&crate::sheet::flat(text));
    let lines = lines(text);
    let drawn = fences(text, is_diagram);
    let (mut out, mut open, mut fold): (String, Vec<&str>, Option<bool>) = (String::new(), Vec::new(), None);
    for (index, line) in lines.iter().enumerate() {
        let content = &text[line.content..line.range.end];
        let (mut wanted, mut body) = block(line, content, index);
        if let Some(found) = drawn.iter().find(|found| found.whole.contains(&line.range.start)) {
            if found.whole.start != line.range.start {
                continue;
            }
            let inner = &text[found.inner.clone()];
            body = draw(inner, &Look::paper()).unwrap_or_else(|_| format!("<pre>{}</pre>", escape(inner)));
        }
        if let Block::Callout { shut, .. } = &line.block {
            fold = *shut;
            shut_all(&mut out, &mut open);
        }
        if let Some(shut) = fold.filter(|_| line.callout.is_some()) {
            wanted = vec![if shut { "details" } else { "details open" }];
        }
        if line.block == Block::Contents {
            body = contents(text, &lines);
        }
        if open != wanted {
            shut_all(&mut out, &mut open);
            wanted.iter().for_each(|tag| out.push_str(&format!("<{tag}>")));
            open = wanted;
        }
        if fold.is_some() && matches!(line.block, Block::Callout { .. }) {
            body = format!("<summary>{}</summary>", body.trim_start_matches("<p>").trim_end_matches("</p>"));
        }
        out.push_str(&body);
        out.push('\n');
    }
    shut_all(&mut out, &mut open);
    out
}

fn shut_all(out: &mut String, open: &mut Vec<&str>) {
    open.drain(..).rev().for_each(|tag| out.push_str(&format!("</{}>", tag.split(' ').next().unwrap_or(tag))));
}

fn contents(text: &str, lines: &[Line]) -> String {
    let row = |(index, line): (usize, &Line)| match line.block {
        Block::Heading(level) => {
            let title = escape(&crate::markdown::plain(&text[line.content..line.range.end]));
            Some(format!("<li style=\"margin-left:{}em\"><a href=\"#s{index}\">{}</a></li>", level - 1, title.trim()))
        }
        _ => None,
    };
    format!("<ul class=\"toc\">{}</ul>", lines.iter().enumerate().filter_map(row).collect::<String>())
}

fn block(line: &Line, content: &str, index: usize) -> (Vec<&'static str>, String) {
    let row = |cell: &str| {
        let part = |range| format!("<{cell}>{}</{cell}>", inline(&content[range]));
        format!("<tr>{}</tr>", cells(content).into_iter().map(part).collect::<String>())
    };
    match &line.block {
        Block::Heading(level) => (vec![], format!("<h{level} id=\"s{index}\">{}</h{level}>", inline(content))),
        Block::Bullet { depth } => (vec!["ul"], format!("<li style=\"margin-left:{}em\">{}</li>", depth, inline(content))),
        Block::Number { depth, number } => (vec!["ol"], format!("<li value=\"{number}\" style=\"margin-left:{depth}em\">{}</li>", inline(content))),
        Block::Task { depth, state } => {
            let mark = if *state == ' ' { "☐" } else { "☑" };
            (vec!["ul class=\"aufgaben\""], format!("<li style=\"margin-left:{depth}em\">{mark} {}</li>", inline(content)))
        }
        Block::Quote { .. } => (vec!["blockquote"], format!("<p>{}</p>", inline(content))),
        Block::Callout { kind, .. } => {
            (vec!["blockquote"], format!("<p><b>{}</b></p>", if content.is_empty() { escape(kind) } else { inline(content) }))
        }
        Block::Fence { .. } | Block::MathFence | Block::TableRule | Block::TableLook | Block::Front => (vec![], String::new()),
        Block::Gap | Block::Note | Block::Contents => (vec![], String::new()),
        Block::Open(wrap) => (vec![], wrap.open()),
        Block::Close => (vec![], CLOSE.into()),
        Block::Code | Block::Math => (vec!["pre"], escape(content)),
        Block::Rule => (vec![], "<hr>".into()),
        Block::TableHead => (vec!["table"], row("th")),
        Block::TableRow => (vec!["table"], row("td")),
        Block::Text | Block::Embed => (vec![], if content.trim().is_empty() { String::new() } else { format!("<p>{}</p>", inline(content)) }),
    }
}

fn inline(text: &str) -> String {
    pieces(text).iter().filter(|piece| !piece.mark && !piece.style.note).map(|piece| wrap(piece, &text[piece.range.clone()])).collect()
}

fn wrap(piece: &Piece, text: &str) -> String {
    let mut out = escape(text);
    let style = piece.style;
    let (up, down) = (style.lift == Lift::Up, style.lift == Lift::Down);
    let plain = style.marked && style.glow.is_none();
    let tags = [(style.code, "code"), (style.bold, "b"), (style.italic, "i"), (style.strike, "s"), (style.under, "u"), (plain, "mark")];
    for (on, tag) in tags.into_iter().chain([(up, "sup"), (down, "sub")]) {
        if on {
            out = format!("<{tag}>{out}</{tag}>");
        }
    }
    if let Some(color) = style.color {
        out = format!("<span style=\"color:{color}\">{out}</span>");
    }
    if let Some(glow) = style.glow {
        out = format!("<mark style=\"background:{glow}\">{out}</mark>");
    }
    match &piece.target {
        Some(Target::Url(address)) => format!("<a href=\"{}\">{out}</a>", escape(address)),
        Some(Target::Page(_) | Target::Tag(_)) => format!("<span class=\"link\">{out}</span>"),
        Some(Target::Math(formula)) => format!("<code class=\"formel\">{}</code>", escape(formula)),
        Some(Target::Note(_)) => format!("<sup>{out}</sup>"),
        _ => out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_and_escapes() {
        let html = render("# A <b>\n- **x**\n- y\n\n| a | b |\n|---|---|\n| 1 | <i> |\n```\n<script>\n```");
        assert!(html.contains("<h1 id=\"s0\">A &lt;b&gt;</h1>"));
        assert!(html.contains("<ul><li style=\"margin-left:0em\"><b>x</b></li>"));
        assert!(html.contains("<td>&lt;i&gt;</td>") && html.contains("&lt;script&gt;") && !html.contains("<script>"));
        assert_eq!(html.matches("<ul>").count(), html.matches("</ul>").count());
    }

    #[test]
    fn draws_diagrams() {
        let html = render("a\n```mermaid\nflowchart TD\n    A --> B\n```\nb\n```mermaid\nquark <\n```");
        assert!(html.contains("<svg") && !html.contains("A --&gt; B") && html.contains("<pre>quark &lt;</pre>"), "{html}");
    }

    #[test]
    fn keeps_the_new_formats() {
        let html = render("[TOC]\n# Eins\n> [!tip]- Mehr\n> innen\n\n<div align=\"center\">\n\nx<sup>2</sup> %%still%%\n\n</div>");
        assert!(html.contains("<a href=\"#s1\">Eins</a>") && html.contains("<h1 id=\"s1\">Eins</h1>"));
        assert!(html.contains("<details><summary><b>Mehr</b></summary>\n<p>innen</p>\n</details>"), "{html}");
        assert!(html.contains("<div align=\"center\">") && html.contains("<sup>2</sup>") && !html.contains("still"));
        let red = render("<span style=\"color: red\">a</span> <mark style=\"background: #0f0\">b</mark>");
        assert!(red.contains("<span style=\"color:#ff0000\">a</span>") && red.contains("<mark style=\"background:#00ff00\">b</mark>"));
    }
}
