use super::Buffer;
use super::tests::after;
use crate::markdown::{Align, Lift, Style, Tint, What};

const CENTER: &str = "<div align=\"center\">";
const RED: &str = "<span style=\"color: #ff0000\">";

fn red() -> Style {
    Style { color: Some(Tint([255, 0, 0])), ..Style::default() }
}

#[test]
fn colors_words_and_parts() {
    let paint = |text: &str| after(text, |b| b.dress(What::Color, red())).replace(RED, "{").replace("</span>", "}");
    assert_eq!(paint("ein |rotes| Wort"), "ein {|rotes|} Wort");
    assert_eq!(paint("ein ro|tes Wort"), "ein {ro|tes} Wort");
    assert_eq!(paint("a |b **c** d| e"), "a {|b **c** d|} e");
    assert_eq!(paint("a |b **c| d** e"), "a |{b }**{c}|** d** e".replace("}|** d", "}| d"));
    assert_eq!(paint("- |eins\n- zwei|"), "- {|eins}\n- {zwei|}");
    assert_eq!(paint("hier |"), "hier {|}");
}

#[test]
fn takes_colors_away_again() {
    let bare = |text: &str| after(text, |b| b.dress(What::Color, Style::default())).replace(RED, "{").replace("</span>", "}");
    let full = |text: &str| text.replace('{', RED).replace('}', "</span>");
    assert_eq!(bare(&full("{|rot|}")), "|rot|");
    assert_eq!(bare(&full("{a |b| c}")), "{a }|b|{ c}");
    let blue = Style { color: Some(Tint([0, 0, 255])), ..Style::default() };
    let text = after(&full("{a |b| c}"), |b| b.dress(What::Color, blue));
    assert_eq!(text.replace(RED, "{").replace("</span>", "}"), "{a }<span style=\"color: #0000ff\">|b|}{ c}");
    assert_eq!(after("**a |b| c** ~~d~~", |b| b.undress()), "**a** |b| **c** ~~d~~");
}

#[test]
fn marker_and_lift_switch() {
    assert_eq!(after("a |b| c", |b| b.switch(What::Mark)), "a ==|b|== c");
    assert_eq!(after("a ==|b|== c", |b| b.switch(What::Mark)), "a |b| c");
    let green = Style { marked: true, glow: Some(Tint([0, 255, 0])), ..Style::default() };
    assert_eq!(after("a ==|b|== c", |b| b.dress(What::Mark, green)), "a <mark style=\"background: #00ff00\">|b|</mark> c");
    assert_eq!(after("m|2|", |b| b.raise(Lift::Up)), "m<sup>|2|</sup>");
    assert_eq!(after("m<sup>|2|</sup>", |b| b.raise(Lift::Up)), "m|2|");
    assert_eq!(after("m<sup>|2|</sup>", |b| b.raise(Lift::Down)), "m<sub>|2|</sub>");
    assert_eq!(after("m<sup>2|</sup>", |b| b.raise(Lift::Up)), "m<sup>2</sup>|");
}

#[test]
fn the_cursor_jumps_over_tags() {
    assert_eq!(after("a<u>b</u>|c", |b| b.left(false)), "a<u>|b</u>c");
    assert_eq!(after("a<u>|b</u>c", |b| b.left(false)), "|a<u>b</u>c");
    assert_eq!(after("a|<u>b</u>c", |b| b.right(false)), "a<u>b|</u>c");
    assert_eq!(after("a<u>b|</u>", |b| b.right(false)), "a<u>b</u>|");
    assert_eq!(after("a<u>b|</u>c", |b| b.right(false)), "a<u>b</u>c|");
    assert_eq!(after("a<u>bc</u>|", |b| b.backspace(false)), "a<u>b|</u>");
    assert_eq!(after("a<u>b</u>|", |b| b.backspace(false)), "a|");
    assert_eq!(after("a|<u>b</u>", |b| b.delete(false)), "a|");
    assert_eq!(after("|a<u>b|c</u>", |b| b.insert("x")), "x|<u>c</u>");
    assert_eq!(after("a<u>b|c</u>d|", |b| b.insert("")), "a<u>b|</u>");
    assert_eq!(after("a<u>b|c</u>", |b| b.enter(false)), "a<u>b</u>\n<u>|c</u>");
    assert_eq!(after("a<u>b|</u>", |b| b.enter(false)), "a<u>b</u>\n|");
    assert_eq!(after("`<u>b</u>|`", |b| b.left(false)), "`<u>b</u|>`");
}

#[test]
fn aligns_lines() {
    let short = |text: String| text.replace(CENTER, "[").replace("<div align=\"right\">", "(").replace("</div>", "]");
    let center = |text: &str| short(after(&text.replace('[', CENTER).replace(']', "</div>"), |b| b.align(Align::Center)));
    assert_eq!(center("a|b"), "[\n\na|b\n\n]\n\n");
    assert_eq!(center("x\na|b\ny"), "x\n[\n\na|b\n\n]\n\ny");
    assert_eq!(center("x\n[\n\na|b\n\n]\n\ny"), "x\na|b\ny");
    assert_eq!(center("[\n\na\nb|\nc\n\n]\n\nd"), "[\n\na\n\n]\n\nb|\n[\n\nc\n\n]\n\nd");
    let right = |text: &str| short(after(&text.replace('[', CENTER).replace(']', "</div>"), |b| b.align(Align::Right)));
    assert_eq!(right("[\n\na|b\n\n]\n\ny"), "(\n\na|b\n\n]\n\ny");
    assert_eq!(right("|x\n[\n\na\n\n]\n\ny|"), "(\n\n|x\na\ny|\n\n]\n\n");
}

#[test]
fn keys_respect_wraps() {
    let run = |text: &str, change: fn(&mut super::Buffer)| {
        after(&text.replace('[', CENTER).replace(']', "</div>"), change).replace(CENTER, "[").replace("</div>", "]")
    };
    assert_eq!(run("[\n\n|a\n\n]\n\ny", |b| b.backspace(false)), "|a\ny");
    assert_eq!(run("[\n\na\n\n]\n\n|y", |b| b.backspace(false)), "[\n\na|\n\n]\n\ny");
    assert_eq!(run("[\n\na\n\n]\n\n|\ny", |b| b.backspace(false)), "[\n\na|\n\n]\n\ny");
    assert_eq!(run("[\n\na|\n\n]\n\ny", |b| b.delete(false)), "[\n\na|\n\n]\n\ny");
    assert_eq!(run("[\n\na\n|\n\n]\n\ny", |b| b.enter(false)), "[\n\na\n\n]\n\n|\ny");
    assert_eq!(run("x|x\n[\n\na|a\n\n]\n\ny", |b| b.insert("")), "x|a\ny");
    assert_eq!(run("x|x\n[\n\naa\n\n]\n\ny|y", |b| b.insert("")), "x|y");
    assert_eq!(run("x|\n[\n\na\n\n]\n\ny", |b| b.right(false)), "x\n[\n\n|a\n\n]\n\ny");
}

#[test]
fn builds_and_changes_columns() {
    let mut buffer = super::Buffer::new("");
    buffer.set_columns(2);
    buffer.insert("links");
    assert_eq!(buffer.columns(), Some(2));
    buffer.right(false);
    buffer.insert("rechts");
    let two = "<div class=\"columns\" style=\"display: flex; gap: 24px\">\n\n<div style=\"flex: 1\">\n\nlinks\n\n</div>\n<div style=\"flex: 1\">\n\nrechts\n\n</div>\n\n</div>\n\n";
    assert_eq!(buffer.text, two);
    buffer.set_columns(3);
    buffer.set_columns(2);
    assert_eq!(buffer.text, two);
    assert!(buffer.text[..buffer.head].ends_with("rechts"));
    buffer.set_columns(1);
    assert_eq!((buffer.text.trim_end(), buffer.columns()), ("links\nrechts", None));
}

#[test]
fn folds_open_and_shut() {
    assert_eq!(after("> [!tip] a|", |b| drop(b.fold(3))), "> [!tip]- a|");
    assert_eq!(after("> [!tip]- a|", |b| drop(b.fold(3))), "> [!tip]+ a|");
    assert_eq!(after("> [!tip]+ a\n> b|\nc", |b| drop(b.fold(3))), "> [!tip]- a|\n> b\nc");
    assert_eq!(after("|a\nb|", |b| b.fold_rows("T")), "> [!section]+ |T|\n> a\n> b");
}

#[test]
fn works_inside_note_boxes() {
    let mut buffer = Buffer::new("> [!section]+ Plan\n> - [ ] eins");
    assert!(buffer.tick(21));
    assert_eq!(buffer.text, "> [!section]+ Plan\n> - [x] eins");
    buffer.go(buffer.text.len(), false);
    buffer.enter(false);
    assert_eq!(buffer.text, "> [!section]+ Plan\n> - [x] eins\n> - [ ] ");
    buffer.enter(false);
    assert_eq!(buffer.text, "> [!section]+ Plan\n> - [x] eins\n> ");
}

#[test]
fn leaves_the_last_wrap() {
    let mut buffer = Buffer::new("<div align=\"center\">\n\nMitte\n\n</div>");
    buffer.go(24, false);
    assert_eq!(buffer.aligned(), crate::markdown::Align::Center);
    assert!(buffer.below());
    assert_eq!(buffer.aligned(), crate::markdown::Align::Left);
    assert!(!buffer.below());
}
