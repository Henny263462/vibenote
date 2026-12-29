use super::*;

fn sample() -> Vec<Vec<[f32; 2]>> {
    let spot = |text: &str| text.split_once(',').map(|(x, y)| [x.parse().unwrap(), y.parse().unwrap()]).unwrap();
    include_str!("sample.txt").lines().map(|line| line.split(' ').map(spot).collect()).collect()
}

#[test]
fn makes_text_of_rows() {
    let row = |text: &str, top: f32| Row { text: text.into(), top, high: 20., ..Row::default() };
    let rows = [row("Einkaufen", 0.), row("• Milch", 40.), row("[] Brot", 80.), row("-5 Grad", 120.), row("Ende", 220.)];
    assert_eq!(text_of(&rows), "Einkaufen\n- Milch\n- [ ] Brot\n-5 Grad\n\nEnde");
    assert_eq!(text_of(&[]), "");
}

#[test]
#[ignore = "needs the handwriting recognition of Windows"]
fn reads_handwriting() {
    assert!(is_ready());
    let strokes = sample();
    let rows = read(&strokes, false).unwrap();
    assert_eq!(text_of(&rows), "Einkaufen\n- Milch\n- Brot und Butter\n\nNicht vergessen");
    let mut used: Vec<usize> = rows.into_iter().flat_map(|row| row.strokes).collect();
    used.sort();
    assert_eq!(used, (0..strokes.len() - 2).collect::<Vec<_>>());
    assert!(read(&[], true).unwrap().is_empty());
}

#[test]
#[ignore = "needs the handwriting recognition of Windows"]
fn reads_from_many_threads() {
    let strokes = sample();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| (0..12).for_each(|_| assert_eq!(read(&strokes, false).unwrap().len(), 4)));
        }
    });
}
