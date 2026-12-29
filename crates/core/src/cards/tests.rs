use super::*;
use jiff::{Span, Zoned, civil::date, tz::TimeZone};

fn sides(text: &str, blanks: bool) -> Vec<(String, String)> {
    find(text, "", blanks).into_iter().map(|card| (card.front, card.back)).collect()
}

fn pair(front: &str, back: &str) -> (String, String) {
    (front.into(), back.into())
}

#[test]
fn finds_cards_in_lines() {
    let text = "# Tiere\n\nHund::dog\n- **Katze** ::: cat\n\n`std::vec` und a::b::c und https://a.de/x::y\n\n```\nfoo :: bar\n```\n::: kein\n";
    assert_eq!(sides(text, false), [pair("Hund", "dog"), pair("**Katze**", "cat"), pair("cat", "**Katze**")]);
    assert_eq!(find(text, "", false)[0].head, "Tiere");
}

#[test]
fn finds_cards_over_many_lines() {
    let text = "Was ist\n**wichtig**?\n?\n- eins\n- zwei\n\nRest\n\nEin Code\n??\n```\na\n\nb\n```\nEnde\n\n?\n";
    let code = "```\na\n\nb\n```\nEnde";
    assert_eq!(sides(text, false), [pair("Was ist\n**wichtig**?", "- eins\n- zwei"), pair("Ein Code", code), pair(code, "Ein Code")]);
}

#[test]
fn asks_for_marked_words_only_with_the_tag() {
    let text = "Die ==Zelle== hat einen ==Kern==.";
    assert!(sides(text, false).is_empty());
    let wanted =
        [pair("Die ==[…]== hat einen Kern.", "Die ==Zelle== hat einen Kern."), pair("Die Zelle hat einen ==[…]==.", "Die Zelle hat einen ==Kern==.")];
    assert_eq!(sides(text, true), wanted);
    assert!(has_tag(&["Karteikarten/Bio".into()]) && !has_tag(&["bio".into()]));
}

#[test]
fn plans_the_next_time() {
    let now: Zoned = date(2026, 12, 29).at(12, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap();
    let mut memory = Memory::default();
    let card = find("Hund::dog", "", false).remove(0);
    assert_eq!(memory.standing(&card.id, &now), Standing::New);
    let due = memory.choices(&card, &now).map(|trace| trace.due);
    assert!(due.windows(2).all(|pair| pair[0] < pair[1]), "{due:?}");
    memory.rate(&card, 0, &now);
    assert_eq!((memory.left(20, &now), memory.standing(&card.id, &now)), (19, Standing::Later));
    let soon = &now + Span::new().minutes(20);
    assert_eq!(memory.standing(&card.id, &soon), Standing::Due);
    assert!(memory.rate(&card, 3, &soon).days >= 1);
    let next = &soon + Span::new().days(1);
    assert_eq!((memory.left(20, &next), memory.fresh), (20, 1));
    let far = &soon + Span::new().days(200);
    let long = memory.rate(&card, 2, &far);
    assert!(long.days > 5 && long.reps == 3, "{long:?}");
}

#[test]
fn keeps_what_you_know_when_a_card_changes() {
    let now = Zoned::now();
    let mut memory = Memory::default();
    let old = find("Hunt::dog\nMaus::mouse", "", false);
    old.iter().for_each(|card| drop(memory.rate(card, 2, &now)));
    let new = find("Hund::dog\nMaus::the mouse\nKuh::cow", "", false);
    memory.adopt(new.iter());
    assert_eq!(new.iter().map(|card| memory.cards.contains_key(&card.id)).collect::<Vec<_>>(), [true, true, false]);
    assert_eq!(memory.cards.len(), 2);
}
