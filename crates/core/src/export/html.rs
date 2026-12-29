use super::escape;
use crate::markdown::{Block, Line, Piece, Target, cells, lines, pieces};

pub fn render(text: &str) -> String {
    let text = &crate::chart::without(&crate::sheet::flat(text));
    let (mut out, mut open): (String, Vec<&str>) = (String::new(), Vec::new());
    for line in lines(text) {
        let content = &text[line.content..line.range.end];
        let (wanted, body) = block(&line, content);
        if open != wanted {
            open.iter().rev().for_each(|tag| out.push_str(&format!("</{}>", tag.split(' ').next().unwrap_or(tag))));
            wanted.iter().for_each(|tag| out.push_str(&format!("<{tag}>")));
            open = wanted;
        }
        out.push_str(&body);
        out.push('\n');
    }
    open.iter().rev().for_each(|tag| out.push_str(&format!("</{}>", tag.split(' ').next().unwrap_or(tag))));
    out
}

fn block(line: &Line, content: &str) -> (Vec<&'static str>, String) {
    let row = |cell: &str| {
        let part = |range| format!("<{cell}>{}</{cell}>", inline(&content[range]));
        format!("<tr>{}</tr>", cells(content).into_iter().map(part).collect::<String>())
    };
    match &line.block {
        Block::Heading(level) => (vec![], format!("<h{level}>{}</h{level}>", inline(content))),
        Block::Bullet { depth } => (vec!["ul"], format!("<li style=\"margin-left:{}em\">{}</li>", depth, inline(content))),
        Block::Number { depth, number } => (vec!["ol"], format!("<li value=\"{number}\" style=\"margin-left:{depth}em\">{}</li>", inline(content))),
        Block::Task { depth, state } => {
            let mark = if *state == ' ' { "☐" } else { "☑" };
            (vec!["ul class=\"aufgaben\""], format!("<li style=\"margin-left:{depth}em\">{mark} {}</li>", inline(content)))
        }
        Block::Quote { .. } => (vec!["blockquote"], format!("<p>{}</p>", inline(content))),
        Block::Callout { kind } => (vec!["blockquote"], format!("<p><b>{}</b></p>", if content.is_empty() { escape(kind) } else { inline(content) })),
        Block::Fence { .. } | Block::MathFence | Block::TableRule | Block::TableLook | Block::Front => (vec![], String::new()),
        Block::Code | Block::Math => (vec!["pre"], escape(content)),
        Block::Rule => (vec![], "<hr>".into()),
        Block::TableHead => (vec!["table"], row("th")),
        Block::TableRow => (vec!["table"], row("td")),
        Block::Text | Block::Embed => (vec![], if content.trim().is_empty() { String::new() } else { format!("<p>{}</p>", inline(content)) }),
    }
}

fn inline(text: &str) -> String {
    pieces(text).iter().filter(|piece| !piece.mark).map(|piece| wrap(piece, &text[piece.range.clone()])).collect()
}

fn wrap(piece: &Piece, text: &str) -> String {
    let mut out = escape(text);
    let style = piece.style;
    for (on, tag) in [(style.code, "code"), (style.bold, "b"), (style.italic, "i"), (style.strike, "s"), (style.under, "u"), (style.marked, "mark")] {
        if on {
            out = format!("<{tag}>{out}</{tag}>");
        }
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
        assert!(html.contains("<h1>A &lt;b&gt;</h1>"));
        assert!(html.contains("<ul><li style=\"margin-left:0em\"><b>x</b></li>"));
        assert!(html.contains("<td>&lt;i&gt;</td>") && html.contains("&lt;script&gt;") && !html.contains("<script>"));
        assert_eq!(html.matches("<ul>").count(), html.matches("</ul>").count());
    }
}
