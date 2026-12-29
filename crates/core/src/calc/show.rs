pub fn show(number: f64, comma: bool) -> String {
    if number == 0. {
        return "0".into();
    }
    let size = number.abs().log10().floor() as i32;
    let text = if (-6..15).contains(&size) {
        let places = (11 - size).clamp(0, 12) as usize;
        let text = format!("{number:.places$}");
        if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
    } else {
        let front = format!("{:.6}", number / 10_f64.powi(size));
        format!("{}e{size}", front.trim_end_matches('0').trim_end_matches('.'))
    };
    let text = if text == "-0" { "0".into() } else { text };
    if comma { text.replace('.', ",") } else { text }
}

pub fn number_of(text: &str) -> Option<f64> {
    let text = text.trim();
    let (text, share) = text.strip_suffix('%').map_or((text, 1.), |text| (text, 100.));
    let bare = |letter: char| letter.is_whitespace() || matches!(letter, '€' | '$' | '£' | '\u{a0}' | '\u{202f}' | '\'');
    let text: String = text.trim_matches(bare).chars().filter(|letter| !matches!(letter, '\'' | '\u{a0}' | '\u{202f}')).collect();
    let text = text.replace('−', "-");
    let starts = text.trim_start_matches(['-', '+']);
    if !starts.starts_with(|letter: char| letter.is_ascii_digit() || matches!(letter, '.' | ',')) {
        return None;
    }
    let (commas, dots) = (text.matches(',').count(), text.matches('.').count());
    let plain = match (commas, dots) {
        (0, 0 | 1) => text,
        (0, _) => grouped(&text, '.').then(|| text.replace('.', ""))?,
        (1, 0) => text.replace(',', "."),
        (_, 0) => grouped(&text, ',').then(|| text.replace(',', ""))?,
        _ if text.rfind(',') > text.rfind('.') => text.replace('.', "").replace(',', "."),
        _ => text.replace(',', ""),
    };
    plain.parse::<f64>().ok().filter(|number| number.is_finite()).map(|number| number / share)
}

fn grouped(text: &str, mark: char) -> bool {
    text.split(mark).skip(1).all(|part| part.len() == 3)
}
