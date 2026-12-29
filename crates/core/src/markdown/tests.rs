use super::*;

fn seen(text: &str) -> String {
    pieces(text).iter().filter(|piece| !piece.mark).map(|piece| &text[piece.range.clone()]).collect()
}

fn style(text: &str, word: &str) -> Style {
    pieces(text).into_iter().find(|piece| &text[piece.range.clone()] == word).unwrap().style
}

fn target(text: &str) -> Option<Target> {
    pieces(text).into_iter().find_map(|piece| piece.target)
}

#[test]
fn hides_marks_and_keeps_text() {
    assert_eq!(seen("**fett** und *schräg* ~~weg~~ ==hell== ++unten++ `code`"), "fett und schräg weg hell unten code");
    assert_eq!(seen(r"\*kein\* Stern"), "*kein* Stern");
    assert_eq!(seen("2 * 3 * 4 und a_b_c"), "2 * 3 * 4 und a_b_c");
    assert_eq!(seen("**offen und *halb"), "**offen und *halb");
}

#[test]
fn nests_styles() {
    let style = style("**a *b* c**", "b");
    assert!(style.bold && style.italic);
    assert_eq!(seen("***x***"), "x");
}

#[test]
fn finds_targets() {
    assert_eq!(target("siehe [[Uni/Mathe|dort]]"), Some(Target::Page("Uni/Mathe".into())));
    assert_eq!(seen("siehe [[Uni/Mathe|dort]]"), "siehe dort");
    assert_eq!(target("[netz](https://a.de/b)"), Some(Target::Url("https://a.de/b".into())));
    assert_eq!(target("(https://a.de/b)."), Some(Target::Url("https://a.de/b".into())));
    assert_eq!(target("ein #tag/unter, ja"), Some(Target::Tag("tag/unter".into())));
    assert_eq!(target("Farbe #123 und a#b"), None);
    assert_eq!(target("Es gilt $x^2$."), Some(Target::Math("x^2".into())));
    assert_eq!(target("Kostet 5$ oder 6$"), None);
    assert_eq!(target("![[bild.png|300]]"), Some(Target::Embed("bild.png".into())));
    assert_eq!(target("wahr[^1]"), Some(Target::Note("1".into())));
}

#[test]
fn covers_every_byte_in_order() {
    let samples = ["**ä** [[ö|ü]] `", "![x](y) $$a$$ *", "[a](b", "]]]][[[[", "****", "====", "`` ` ``", "#", "[^]", "_*_*_", "https://", "\\"];
    for text in samples {
        let mut at = 0;
        for piece in pieces(text) {
            assert_eq!(piece.range.start, at, "{text}");
            at = piece.range.end;
        }
        assert_eq!(at, text.len(), "{text}");
    }
}

fn blocks(text: &str) -> Vec<Block> {
    lines(text).into_iter().map(|line| line.block).collect()
}

#[test]
fn knows_every_single_line() {
    let text = "# A\n- b\n  - [x] c\n3. d\n> e\n> [!warning] f\n---\ng\n![[h.png]]\n#tag";
    let expected = [
        Block::Heading(1),
        Block::Bullet { depth: 0 },
        Block::Task { depth: 1, state: 'x' },
        Block::Number { depth: 0, number: 3 },
        Block::Quote { depth: 1 },
        Block::Callout { kind: "warning".into(), shut: None },
        Block::Rule,
        Block::Text,
        Block::Embed,
        Block::Text,
    ];
    assert_eq!(blocks(text), expected);
    let found = lines(text);
    let contents: Vec<&str> = found.iter().map(|line| &text[line.content..line.range.end]).collect();
    assert_eq!(contents, ["A", "b", "c", "d", "e", "f", "---", "g", "![[h.png]]", "#tag"]);
}

#[test]
fn keeps_groups_together() {
    let text = "```rust\n# kein Titel\n```\nx\n| a | b |\n|---|---|\n| 1 | 2 |\nEnde\n$$\nx^2\n$$\nweiter";
    let found = lines(text);
    let groups: Vec<usize> = found.iter().map(|line| line.group).collect();
    assert_eq!(groups, [0, 0, 0, 3, 4, 4, 4, 7, 8, 8, 8, 11]);
    assert_eq!(found[1].block, Block::Code);
    assert_eq!(found[5].block, Block::TableRule);
    assert_eq!(found[7].block, Block::Text);
    assert_eq!(found[11].block, Block::Text);
}

#[test]
fn reads_front_matter_only_at_the_start() {
    assert_eq!(blocks("---\ntags: a\n---\nx"), [Block::Front, Block::Front, Block::Front, Block::Text]);
    assert_eq!(blocks("---\nx"), [Block::Rule, Block::Text]);
}

#[test]
fn survives_unfinished_and_empty_tasks() {
    assert_eq!(blocks("- [ ]"), [Block::Task { depth: 0, state: ' ' }]);
    assert_eq!(lines("- [ ]")[0].content, 5);
    assert_eq!(blocks("- [ä"), [Block::Bullet { depth: 0 }]);
    assert_eq!(blocks("```\nx"), [Block::Fence { language: String::new() }, Block::Code]);
    assert_eq!(lines("").len(), 1);
}

#[test]
fn reads_html_styles() {
    let text =
        "a <span style=\"color: #ff0000\">rot **fett**</span> x<sup>2</sup> H<sub>2</sub>O <mark style=\"background: #00ff00\">grün</mark> <u>u</u>";
    assert_eq!(seen(text), "a rot fett x2 H2O grün u");
    assert_eq!(style(text, "fett").color, Some(Tint([255, 0, 0])));
    assert!(style(text, "fett").bold && style(text, "u").under);
    let green = style(text, "grün");
    assert_eq!((green.marked, green.glow), (true, Some(Tint([0, 255, 0]))));
    assert_eq!(style("x<sup>2</sup>", "2").lift, Lift::Up);
    assert_eq!(style("<sup>a<sup>b</sup>c</sup>", "c").lift, Lift::Up);
    assert_eq!(pieces("<sup></sup>").len(), 2);
}

#[test]
fn leaves_other_angles_alone() {
    for text in ["a < b und b > c", "<sup>offen", "</sup>", "<span>x</span>", "<br>", "<superb>x</superb>", "Vec<u8>", "<b", "<", "<!-- x -->"] {
        assert_eq!(seen(text), text);
    }
    assert_eq!(seen("`<sup>2</sup>`"), "<sup>2</sup>");
}

#[test]
fn comments_are_quiet() {
    assert!(style("a %% leise %% b", " leise ").note);
    assert_eq!(seen("100 %% x"), "100 %% x");
    assert_eq!(blocks("%%\n# a\n%%\nb"), [Block::Note, Block::Note, Block::Note, Block::Text]);
    assert_eq!(blocks("%%\n# a"), [Block::Text, Block::Heading(1)]);
    assert_eq!(blocks("%% x %%"), [Block::Text]);
}

#[test]
fn wraps_hide_their_edges() {
    let center = Block::Open(Wrap::Align(Align::Center));
    let text = "a\n<div align=\"center\">\n\nb\n\n</div>\n\nc";
    assert_eq!(blocks(text), [Block::Text, center.clone(), Block::Gap, Block::Text, Block::Gap, Block::Close, Block::Gap, Block::Text]);
    assert_eq!(blocks("<div align=\"center\">\nb"), [Block::Text, Block::Text]);
    assert_eq!(blocks("<div>\n\nb\n\n</div>"), vec![Block::Text; 5]);
    assert_eq!(blocks("<div align=\"center\">\n\n</div>\n"), [center, Block::Text, Block::Close, Block::Text]);
    let pair = Wrap::Columns.around(&format!("{}\n{}", Wrap::Column(1).around("a"), Wrap::Column(2).around("")));
    let found = lines(&pair);
    let seen: Vec<&str> = found.iter().filter(|line| !line.hidden()).map(|line| &pair[line.range.clone()]).collect();
    assert_eq!(seen, ["a", ""]);
    let spans = spans(&found);
    assert_eq!(
        spans.iter().map(|span| (span.wrap, span.up)).collect::<Vec<_>>(),
        [(Wrap::Columns, None), (Wrap::Column(1), Some(0)), (Wrap::Column(2), Some(0))]
    );
    assert_eq!(spans[0].lines, 0..found.len() - 1);
}

#[test]
fn knows_folds_and_contents() {
    assert_eq!(blocks("> [!tip]- x\n> y"), [Block::Callout { kind: "tip".into(), shut: Some(true) }, Block::Quote { depth: 1 }]);
    assert_eq!(blocks("> [!tip]+ x"), [Block::Callout { kind: "tip".into(), shut: Some(false) }]);
    assert_eq!(blocks("[TOC]\n[toc] x"), [Block::Contents, Block::Text]);
}
