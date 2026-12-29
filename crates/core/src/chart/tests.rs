use super::*;

const TEXT: &str = "| Monat | Umsatz | Notiz | Kosten |\n| - | - | - | - |\n| Jan | 1200 € | gut | 800 |\n| Feb | =B2*2 |  | 900 |\n|  | =SUM(B2:B3) |  |  |\n<!-- sheet {\"name\":\"Zahlen\"} -->\n\n```chart\ntype: line\ntable: zahlen\nfoo: bar\nstyle: smooth, labels\n```\n";

fn data(plan: &Plan, text: &str) -> Data {
    Data::new(plan, &Data::grid(plan, text, text.len()).unwrap())
}

#[test]
fn reads_and_writes_plans() {
    let found = &charts(TEXT)[0];
    let plan = Plan::read(&TEXT[found.inner.clone()]);
    assert_eq!((plan.kind, plan.has(Trait::Smooth), plan.rest.len()), (Kind::Line, true, 1));
    assert_eq!(Plan::read(&plan.write()), plan);
    let odd = Plan { y: vec!["a, b".into(), "c".into()], data: "x;y\n1;2".into(), height: Some(300.), ..Plan::default() };
    assert_eq!(Plan::read(&odd.write()), odd);
    assert_eq!(charts("```chart\n```")[0].inner, 9..9);
    for text in ["```chart", "```chart\n```", "```chart\ntype: pie\n```\nEnde"] {
        let found = &charts(text)[0];
        let mut new = text.to_string();
        new.replace_range(found.inner.clone(), &found.put(text, &odd));
        assert_eq!(Plan::read(&new[charts(&new)[0].inner.clone()]), odd, "{new}");
    }
}

#[test]
fn takes_numbers_from_tables() {
    let found = data(&Plan::read("table: Zahlen"), TEXT);
    assert_eq!(found.labels, ["Jan", "Feb"]);
    assert_eq!(found.series.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Umsatz", "Kosten"]);
    assert_eq!(found.series[0].values, [Some(1200.), Some(2400.)]);
    assert_eq!(data(&Plan::read("y: kosten"), TEXT).series.len(), 1);
    assert!(Data::grid(&Plan::read("table: fehlt"), TEXT, 0).is_none());
    let own = data(&Plan::read("type: pie\ndata:\nOrt;Leute\nBonn;3,5\nKöln;0\nUlm;2"), "");
    assert_eq!((own.labels.len(), own.series[0].values[0]), (2, Some(3.5)));
}

#[test]
fn folds_what_is_too_much() {
    let rows: String = (1..=12).map(|row| format!("O{row};{row}\n")).collect();
    let many = data(&Plan::read(&format!("type: donut\ndata:\nOrt;Zahl\n{rows}")), "");
    assert_eq!((many.labels.len(), many.series[0].values[7]), (8, Some(15.)));
    let head: String = (1..=11).map(|column| format!(";S{column}")).collect();
    let wide = data(&Plan::read(&format!("data:\nx{head}\na{}", ";1".repeat(11))), "");
    assert_eq!((wide.series.len(), wide.series[7].values[0]), (8, Some(4.)));
}

#[test]
fn finds_round_steps() {
    let scale = Scale::new(0., 2310., 5, true);
    assert_eq!((scale.from, scale.to, scale.step), (0., 2500., 500.));
    assert_eq!(Scale::new(-70., 1070., 5, true).from, -250.);
    assert_eq!(Scale::new(0.1, 0.35, 5, true).ticks().len(), 5);
    assert_eq!(Scale::new(0.1, 0.35, 5, true).places(), 1);
    assert_eq!(Scale::new(5., 5., 4, false).ticks().first(), Some(&2.));
    assert!(Scale::new(f64::NAN, 0., 4, true).to > 0.);
}
