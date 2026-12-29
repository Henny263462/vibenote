use super::refs::{Axis, deleted, inserted, shift};
use super::*;
use crate::text::Buffer;

const TEXT: &str = "Oben\n\n| Ware | Preis | Menge | Summe |\n| --- | ---: | --- | --- |\n| Birne | 2,50 | 4 | =B2*C2 |\n| Apfel | 1,20 | 10 | =B3*C3 |\n|  |  |  | =SUMME(D2:D3) |\n<!-- sheet {\"name\":\"Korb\",\"styles\":{\"D\":{\"format\":\"#,##0.00 €\"},\"B2\":{\"fill\":\"yellow\"}}} -->\n\nUnten";

fn shown(table: &Table) -> Vec<Vec<String>> {
    let work = Work::new(&table.grid);
    let one = |spot: Spot| match work.at(spot) {
        Ok(value) => format(table.grid.style(spot).format.as_deref(), &value, true),
        Err(fault) => fault.to_string(),
    };
    (0..table.grid.rows.len()).map(|row| (0..table.grid.columns()).map(|column| one(Spot { row, column })).collect()).collect()
}

#[test]
fn works_out_a_table() {
    let table = &Table::all(TEXT)[0];
    let shown = shown(table);
    assert_eq!(shown[1], ["Birne", "2,5", "4", "10,00 €"]);
    assert_eq!(shown[3][3], "22,00 €");
    assert_eq!(table.grid.look.as_ref().unwrap().name.as_deref(), Some("Korb"));
    assert!(TEXT[table.range.clone()].ends_with("-->"));
    assert_eq!(Table::all(&table.grid.write())[0].grid, table.grid);
}

#[test]
fn finds_circles_and_long_chains() {
    let mut text = String::from("| a | b |\n| - | - |\n| =B2 | =A2 |\n| =C9 | =1/0 |\n");
    for row in 4..3000 {
        text.push_str(&format!("| =A{}+1 | |\n", row + 1));
    }
    text.push_str("| 1 | |");
    let work = Work::new(&Table::all(&text)[0].grid);
    let at = |row: usize, column: usize| work.at(Spot { row, column });
    assert_eq!((at(1, 0), at(1, 1)), (Err(crate::calc::Fault::Loop), Err(crate::calc::Fault::Loop)));
    assert_eq!((at(2, 0), at(2, 1)), (Ok(crate::calc::Value::Blank), Err(crate::calc::Fault::Divide)));
    assert_eq!(at(3, 0), Ok(crate::calc::Value::Number(2997.)));
}

#[test]
fn keeps_references_right() {
    assert_eq!(inserted("=SUM(B2:B5)+$C$3", Axis::Row, 2, false), "=SUM(B2:B6)+$C$4");
    assert_eq!(inserted("=SUM(B2:B5)", Axis::Row, 5, true), "=SUM(B2:B6)");
    assert_eq!(areas("=SUM(b5:$A2)*C1")[0].1, Spot { row: 1, column: 0 });
    assert_eq!(deleted("=SUM(B2:B5)", Axis::Row, 4), "=SUM(B2:B4)");
    assert_eq!(deleted("=B2+B3", Axis::Row, 1), "=#REF!+B2");
    assert_eq!(deleted("=A1&\"A1\"&C1", Axis::Column, 1), "=A1&\"A1\"&B1");
    assert_eq!(shift("=B2*$B$1+B$1+LOG10(4)", 1, 1), "=C3*$B$1+C$1+LOG10(4)");
}

#[test]
fn changes_a_table_in_the_text() {
    let mut buffer = Buffer::new(TEXT);
    buffer.go(TEXT.find("Birne").unwrap(), false);
    buffer.table(|grid, spot| {
        grid.sort(0, false);
        grid.add_row(1);
        spot
    });
    let table = &Table::all(&buffer.text)[0];
    let shown = shown(table);
    assert_eq!((shown[2][0].as_str(), shown[2][3].as_str()), ("Apfel", "12,00 €"));
    assert_eq!(table.grid.rows[4][3], "=SUMME(D2:D4)");
    assert_eq!(table.grid.style(Spot { row: 3, column: 1 }).fill.as_deref(), Some("yellow"));
    assert!(buffer.text.ends_with("-->\n\nUnten"));
}

#[test]
fn fills_and_sums() {
    let mut grid = Table::all("| n | x |\n| - | - |\n| 1 | =A2^2 |\n| 2 |  |\n| 3 |  |")[0].grid.clone();
    grid.fill_down(Spot { row: 1, column: 1 });
    assert_eq!(grid.rows[3][1], "=A4^2");
    assert_eq!(grid.total(1, "SUM"), Spot { row: 4, column: 1 });
    assert_eq!(grid.rows[4][1], "=SUM(B2:B4)");
    grid.paste(Spot { row: 4, column: 1 }, &[vec!["a|b".into(), "c".into()]]);
    assert_eq!((grid.rows[4][1].as_str(), grid.columns()), ("a\\|b", 3));
}

#[test]
fn writes_numbers_as_wished() {
    let of = |code: &str, number: f64, comma: bool| format(Some(code), &crate::calc::Value::Number(number), comma);
    assert_eq!(of("#,##0.00 €", 1234567.891, true), "1.234.567,89 €");
    assert_eq!(of("$#,##0", -1234.5, false), "-$1,234");
    assert_eq!(of("0.0 %", 0.256, true), "25,6 %");
    assert_eq!(of("0.0", -0.01, true), "0,0");
}

#[test]
fn walks_through_the_cells() {
    let mut buffer = Buffer::new(TEXT);
    buffer.go(TEXT.find("=SUMME").unwrap(), false);
    buffer.enter(false);
    assert_eq!(Table::all(&buffer.text)[0].grid.rows.len(), 5);
    buffer.insert("7");
    buffer.tab(false);
    assert_eq!(Table::at(&buffer.text, buffer.head).unwrap().spot(buffer.head), Some(Spot { row: 5, column: 0 }));
    buffer.go(buffer.text.find("Unten").unwrap(), false);
    buffer.backspace(false);
    buffer.backspace(false);
    assert_eq!(Table::all(&buffer.text).len(), 1);
    assert!(buffer.text.contains("-->\nUnten"), "{}", buffer.text);
}

#[test]
fn exports_values() {
    let flat = flat(TEXT);
    assert!(flat.contains("10,00 €") || flat.contains("10.00 €"));
    assert!(!flat.contains("sheet") && !flat.contains('='));
}
