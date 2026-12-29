use super::*;

pub(super) fn at(text: &str) -> Buffer {
    let places: Vec<usize> = text.match_indices('|').map(|(index, _)| index).collect();
    let mut buffer = Buffer { text: text.replace('|', ""), anchor: places[0], head: places[0] };
    if let Some(second) = places.get(1) {
        buffer.head = second - 1;
    }
    buffer
}

fn show(buffer: &Buffer) -> String {
    let mut text = buffer.text.clone();
    text.insert(buffer.range().end, '|');
    if !buffer.is_empty() {
        text.insert(buffer.range().start, '|');
    }
    text
}

pub(super) fn after(text: &str, change: impl FnOnce(&mut Buffer)) -> String {
    let mut buffer = at(text);
    change(&mut buffer);
    show(&buffer)
}

#[test]
fn continues_and_ends_lists() {
    assert_eq!(after("- eins|", |b| b.enter(false)), "- eins\n- |");
    assert_eq!(after("- eins\n- |", |b| b.enter(false)), "- eins\n|");
    assert_eq!(after("- [x] eins|", |b| b.enter(false)), "- [x] eins\n- [ ] |");
    assert_eq!(after("1. a|\n2. b", |b| b.enter(false)), "1. a\n2. |\n3. b");
    assert_eq!(after("- a\n    - |", |b| b.enter(false)), "- a\n- |");
    assert_eq!(after("- a|", |b| b.enter(true)), "- a\n|");
    assert_eq!(after("> a|", |b| b.enter(false)), "> a\n> |");
}

#[test]
fn backspace_first_removes_the_bullet() {
    assert_eq!(after("- |eins", |b| b.backspace(false)), "|eins");
    assert_eq!(after("- a\n    - |b", |b| b.backspace(false)), "- a\n- |b");
    assert_eq!(after("a👨‍👩‍👧|", |b| b.backspace(false)), "a|");
    assert_eq!(after("eins zwei|", |b| b.backspace(true)), "eins |");
    assert_eq!(after("ab\n|cd", |b| b.backspace(false)), "ab|cd");
    assert_eq!(after("|", |b| b.backspace(false)), "|");
}

#[test]
fn moves_past_hidden_prefixes() {
    assert_eq!(after("eins\n- |zwei", |b| b.left(false)), "eins|\n- zwei");
    assert_eq!(after("eins|\n- [ ] zwei", |b| b.right(false)), "eins\n- [ ] |zwei");
    assert_eq!(after("- eins zwei|", |b| b.home(false)), "- |eins zwei");
    assert_eq!(after("a bc| d", |b| b.word_left(false)), "a |bc d");
    assert_eq!(after("ä|ö", |b| b.left(false)), "|äö");
}

#[test]
fn toggles_marks() {
    assert_eq!(after("ein |Wort| da", |b| b.toggle("**")), "ein **|Wort|** da");
    assert_eq!(after("ein **|Wort|** da", |b| b.toggle("**")), "ein |Wort| da");
    assert_eq!(after("ein |**Wort**| da", |b| b.toggle("**")), "ein |Wort| da");
    assert_eq!(after("**|Wort|**", |b| b.toggle("*")), "***|Wort|***");
    assert_eq!(after("***|Wort|***", |b| b.toggle("*")), "**|Wort|**");
    assert_eq!(after("ein Wo|rt da", |b| b.toggle("**")), "ein **Wo|rt** da");
    assert_eq!(after("ein | da", |b| b.toggle("`")), "ein `|` da");
    assert_eq!(after("ein **fett|**", |b| b.toggle("**")), "ein **fett**|");
    assert_eq!(after("ein **zwei |** da", |b| b.toggle("**")), "ein **zwei **| da");
    assert_eq!(after("ein **|** da", |b| b.toggle("**")), "ein | da");
    assert_eq!(after("ein *schief|*", |b| b.toggle("*")), "ein *schief*|");
    assert_eq!(after("|- a\n- b|", |b| b.toggle("**")), "|- **a**\n- **b**|");
}

#[test]
fn changes_blocks() {
    assert_eq!(after("ei|ns", |b| b.set_look(Look::Heading(2))), "## ei|ns");
    assert_eq!(after("## ei|ns", |b| b.set_look(Look::Heading(2))), "ei|ns");
    assert_eq!(after("- ei|ns", |b| b.set_look(Look::Task)), "- [ ] ei|ns");
    assert_eq!(after("|a\nb|", |b| b.set_look(Look::Number)), "|1. a\n2. b|");
    assert_eq!(after("- a|", |b| b.tab(false)), "    - a|");
    assert_eq!(after("    - a|", |b| b.tab(true)), "- a|");
}

#[test]
fn ticks_tasks() {
    let mut buffer = Buffer::new("- [ ] a\n- [x] b");
    assert!(buffer.tick(3) && buffer.tick(10) && !Buffer::new("a").tick(0));
    assert_eq!(buffer.text, "- [x] a\n- [ ] b");
}

#[test]
fn walks_through_tables() {
    let table = "| a | b |\n| --- | --- |\n| c | d |";
    let mut buffer = Buffer::new(table);
    assert_eq!(buffer.head, 2);
    buffer.tab(false);
    assert_eq!(buffer.selected(), "b");
    buffer.tab(false);
    assert_eq!(buffer.selected(), "c");
    buffer.tab(false);
    buffer.tab(false);
    assert_eq!(buffer.text, format!("{table}\n|  |  |"));
    buffer.insert("neu");
    assert!(buffer.text.ends_with("\n| neu |  |"));
    buffer.table(|grid, spot| {
        grid.add_column(spot.column + 1);
        spot
    });
    assert!(buffer.text.starts_with("| a   |     | b   |\n| --- | --- | --- |"));
}

#[test]
fn a_table_survives_backspace() {
    let mut buffer = Buffer::new("| a | b |\n|---|---|\n|  | d |");
    buffer.tab(false);
    buffer.head = buffer.anchor;
    buffer.backspace(false);
    assert_eq!(buffer.text, "| a | b |\n|---|---|\n|  | d |");
}

#[test]
fn pastes_links_over_words() {
    assert_eq!(after("sieh |hier|", |b| b.paste("https://a.de")), "sieh [hier](https://a.de)|");
    assert_eq!(after("|", |b| b.paste("a\r\nb")), "a\nb|");
}

#[test]
fn moves_lines() {
    assert_eq!(after("a\nb|\nc", |b| b.move_lines(false)), "b|\na\nc");
    assert_eq!(after("a\nb|\nc", |b| b.move_lines(true)), "a\nc\nb|");
    assert_eq!(after("1. a|\n2. b", |b| b.move_lines(true)), "1. b\n2. a|");
}

#[test]
fn puts_blocks_on_their_own_line() {
    assert_eq!(after("a|", |b| b.put_block("---", 3)), "a\n---|\n");
    assert_eq!(after("|", |b| b.put_block("```\n\n```", 4)), "```\n|\n```\n");
    assert_eq!(after("```\na|b\n```\nc", |b| b.put_block("---", 3)), "```\nab\n```\n---|\nc");
}

#[test]
fn finds_and_swaps_words() {
    let text = "Über über ÜBERALL ab aab";
    let found = find(text, "über");
    assert_eq!(found.iter().map(|range| &text[range.clone()]).collect::<Vec<_>>(), ["Über", "über", "ÜBER"]);
    assert_eq!(swap(text, &found, "x"), "x x xALL ab aab");
    assert_eq!(find("aaa", "aa"), [0..2]);
    assert_eq!(find("aab", "ab"), [1..3]);
    assert!(find("a", "").is_empty() && find("a", "ab").is_empty());
}

#[test]
fn tab_leaves_the_end_of_a_table_row() {
    let table = "| a | b |\n| --- | --- |\n| 1 | 2 |";
    let mut buffer = Buffer::new(table);
    (buffer.anchor, buffer.head) = (table.len(), table.len());
    buffer.tab(true);
    assert_eq!(buffer.selected(), "2");
    (buffer.anchor, buffer.head) = (table.len(), table.len());
    buffer.tab(false);
    buffer.insert("3");
    assert_eq!(buffer.text, format!("{table}\n| 3 |  |"));
}
