use super::*;

struct Empty;

impl Scope for Empty {
    fn name(&self, _: &str) -> Option<Value> {
        None
    }

    fn cell(&self, _: Spot) -> Done {
        Err(Fault::Place)
    }
}

fn run(text: &str) -> String {
    match parse(text).and_then(|node| node.run(&Empty)) {
        Ok(Value::Number(number)) => show(number, false),
        Ok(value) => value.text(),
        Err(fault) => fault.to_string(),
    }
}

fn line(text: &str) -> Option<String> {
    answer(text, text.len())
}

#[test]
fn works_out_terms() {
    for (text, wanted) in [
        ("1+2*3", "7"),
        ("-2^2", "-4"),
        ("2^3^2", "512"),
        ("(1+2)*3", "9"),
        ("0.1+0.2", "0.3"),
        ("0,1+0,2", "0.3"),
        ("10/4", "2.5"),
        ("12:4", "3"),
        ("3x4", "12"),
        ("2pi", "6.28318530718"),
        ("2(3+4)", "14"),
        ("5!", "120"),
        ("√16+1", "5"),
        ("wurzel aus 16", "4"),
        ("3²", "9"),
        ("200+10%", "220"),
        ("50%*8", "4"),
        ("7 mod 3", "1"),
        ("sin(30°)", "0.5"),
        ("max(1,2)", "2"),
        ("max(1,5; 1,2)", "1.5"),
        ("wurzel(2,25)", "1.5"),
        ("round(3.14159, 2)", "3.14"),
        ("runden(2,345; 2)", "2.35"),
        ("log(8; 2)", "3"),
        ("binom(5; 2)", "10"),
        ("ggT(12; 18)", "6"),
        ("1e3*2", "2000"),
        ("if(2>1; \"a\"; \"b\")", "a"),
        ("1/0", "#DIV/0!"),
        ("foo+1", "#NAME?"),
        ("sqrt(-1)", "#VALUE!"),
        ("2 3", "#SYNTAX!"),
        ("(1", "#SYNTAX!"),
    ] {
        assert_eq!(run(text), wanted, "{text}");
    }
}

#[test]
fn answers_while_typing() {
    for (text, wanted) in [
        ("1+2=", Some("3")),
        ("wurzel(2*pi+3)=", Some("3.04683201164")),
        ("Rent 500+200=", Some("700")),
        ("1+2=3 +4=", Some("7")),
        ("a = 5\nb = 2*a = 10\na*b=", Some("50")),
        ("3 * 4,50€=", Some("13,5 €")),
        ("- 2+2=", Some("4")),
        ("| a | 2+3=", Some("5")),
        ("1+2=3 und wurzel(9)+1=", Some("4")),
        ("3 und (4+5)=", Some("9")),
        ("foo * 3+4=", None),
        ("x=", None),
        ("5=", None),
        ("a ==", None),
        ("`1+2=", None),
        ("hello=", None),
    ] {
        assert_eq!(line(text).as_deref(), wanted, "{text}");
    }
}

#[test]
fn reads_numbers_people_write() {
    for (text, wanted) in [
        ("3,5", Some(3.5)),
        ("1.234,56 €", Some(1234.56)),
        ("1,234.56", Some(1234.56)),
        ("1.234.567", Some(1234567.)),
        ("12 %", Some(0.12)),
        ("-4", Some(-4.)),
        ("abc", None),
        ("12 kg", None),
        ("2026-12-29", None),
        ("", None),
    ] {
        assert_eq!(number_of(text), wanted, "{text}");
    }
}

#[test]
fn names_cells() {
    assert_eq!(Spot::read("B3"), Some(Spot { row: 2, column: 1 }));
    assert_eq!(Spot::read("$AA$10"), Some(Spot { row: 9, column: 26 }));
    assert_eq!(Spot { row: 0, column: 27 }.to_string(), "AB1");
    assert_eq!(Spot::read("abc1"), None);
}
