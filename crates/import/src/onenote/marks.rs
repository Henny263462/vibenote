use vibenote_core::markdown::{Block, Style, Target, What, lines, pieces};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub style: Style,
    pub link: Option<String>,
    pub math: bool,
}

type Signs = [Option<(String, String)>; 7];

pub fn line(runs: &[Run], wide_math: bool) -> String {
    let runs = joined(runs);
    if let [only] = runs.as_slice()
        && only.math
        && wide_math
    {
        return format!("$${}$$", only.text.trim());
    }
    let wanted = letters_of(&runs);
    let ways = [(false, true), (true, true), (false, false), (true, false)];
    let tries = ways.iter().map(|(escape, styled)| written(&runs, *escape, *styled));
    let mut last = String::new();
    for (index, text) in tries.enumerate() {
        let styled = index < 2;
        let seen = letters_in(&text);
        let same = seen.len() == wanted.len()
            && seen
                .iter()
                .zip(&wanted)
                .all(|(seen, wanted)| seen.letter == wanted.letter && seen.kind == wanted.kind && (!styled || seen.style == wanted.style));
        if same {
            return text;
        }
        last = text;
    }
    last
}

pub fn guard(text: String) -> String {
    let start = text.len() - text.trim_start().len();
    let alone = lines(&text);
    let rule = text.contains('|') && text.contains('-') && text.chars().all(|letter| "|-: ".contains(letter));
    let safe = matches!(alone.first().map(|line| &line.block), Some(Block::Text | Block::Bullet { .. } | Block::Number { .. } | Block::Embed));
    if (safe && !rule) || !text[start..].starts_with(|letter: char| letter.is_ascii_punctuation()) {
        return text;
    }
    format!("{}\\{}", &text[..start], &text[start..])
}

fn joined(runs: &[Run]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for run in runs.iter().filter(|run| !run.text.is_empty()) {
        match out.last_mut() {
            Some(last) if last.style == run.style && last.link == run.link && last.math == run.math && !run.math => last.text.push_str(&run.text),
            _ => out.push(run.clone()),
        }
    }
    out
}

fn wanted(style: Style) -> Signs {
    What::ALL.map(|what| what.signs(&style))
}

fn written(runs: &[Run], escape: bool, styled: bool) -> String {
    let mut out = String::new();
    let mut open: Vec<(usize, (String, String))> = Vec::new();
    let mut gap = String::new();
    for (index, run) in runs.iter().enumerate() {
        let style = wanted(if styled && !run.math { run.style } else { Style::default() });
        let body = run.text.trim();
        if body.is_empty() {
            gap.push_str(&run.text);
            continue;
        }
        let front = &run.text[..run.text.len() - run.text.trim_start().len()];
        let back = &run.text[run.text.trim_end().len()..];
        let keep = open.iter().take_while(|(mark, signs)| style[*mark].as_ref() == Some(signs)).count();
        open.drain(keep..).rev().for_each(|(_, signs)| out.push_str(&signs.1));
        out.push_str(&gap);
        out.push_str(front);
        gap = back.to_string();
        let fresh = style.into_iter().enumerate().filter(|(mark, _)| !open.iter().any(|own| own.0 == *mark));
        let mut fresh: Vec<(usize, (String, String))> = fresh.filter_map(|(mark, signs)| Some((mark, signs?))).collect();
        fresh.sort_by_key(|(mark, signs)| {
            std::cmp::Reverse(runs[index..].iter().take_while(|next| wanted(next.style)[*mark].as_ref() == Some(signs)).count())
        });
        fresh.iter().for_each(|(_, signs)| out.push_str(&signs.0));
        open.extend(fresh);
        out.push_str(&core(run, body, escape, styled));
    }
    open.iter().rev().for_each(|(_, signs)| out.push_str(&signs.1));
    out.push_str(&gap);
    out
}

fn core(run: &Run, body: &str, escape: bool, styled: bool) -> String {
    if run.math {
        return format!("${body}$");
    }
    let code = styled && run.style.code && !body.contains('`');
    let shown = match (code, escape) {
        (true, _) => format!("`{body}`"),
        (_, true) => escaped(body),
        _ => body.to_string(),
    };
    match &run.link {
        Some(link) if link == body => link.clone(),
        Some(link) if link.starts_with('@') => format!("[[{link}|{}]]", body.replace(['[', ']', '|'], " ")),
        Some(link) => format!("[{shown}]({})", link.replace(' ', "%20").replace('(', "%28").replace(')', "%29")),
        None => shown,
    }
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for letter in text.chars() {
        if "\\*_~=+`$[]<%".contains(letter) {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

#[derive(Debug, PartialEq)]
struct Letter {
    letter: char,
    style: Style,
    kind: u8,
}

fn letters_of(runs: &[Run]) -> Vec<Letter> {
    let mut out = Vec::new();
    for run in runs {
        let kind = if run.math { 1 } else { run.link.as_ref().is_some_and(|link| link.starts_with('@')) as u8 * 2 };
        let style = if run.math { Style::default() } else { run.style };
        let text = if run.math { format!("${}$", run.text.trim()) } else { run.text.clone() };
        let text = if kind == 2 { text.replace(['[', ']', '|'], " ") } else { text };
        out.extend(text.chars().filter(|letter| !letter.is_whitespace()).map(|letter| Letter { letter, style, kind }));
    }
    out
}

fn letters_in(text: &str) -> Vec<Letter> {
    let mut out = Vec::new();
    for piece in pieces(text).into_iter().filter(|piece| !piece.mark) {
        let kind = match piece.target {
            None | Some(Target::Url(_) | Target::Tag(_)) => 0,
            Some(Target::Math(_)) => 1,
            Some(Target::Page(_)) => 2,
            Some(_) => 3,
        };
        let style = if kind == 1 { Style::default() } else { piece.style };
        out.extend(text[piece.range].chars().filter(|letter| !letter.is_whitespace()).map(|letter| Letter { letter, style, kind }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibenote_core::markdown::{Lift, Tint};

    fn run(text: &str, change: impl FnOnce(&mut Style)) -> Run {
        let mut style = Style::default();
        change(&mut style);
        Run { text: text.into(), style, ..Run::default() }
    }

    fn plain(text: &str) -> Run {
        run(text, |_| {})
    }

    #[test]
    fn writes_styles_around_words() {
        let runs = [plain("Das ist"), run(" wichtig ", |style| style.bold = true), plain("und "), run("schief", |style| style.italic = true)];
        assert_eq!(line(&runs, true), "Das ist **wichtig** und *schief*");
        let both = Style { bold: true, italic: true, ..Style::default() };
        let runs = [run("a", |style| style.bold = true), Run { text: "b".into(), style: both, ..Run::default() }, plain("c")];
        assert_eq!(line(&runs, true), "**a*b***c");
    }

    #[test]
    fn writes_colors_and_lifts() {
        let red = |style: &mut Style| style.color = Some(Tint([255, 0, 0]));
        assert_eq!(line(&[plain("ganz"), run(" rot", red)], true), "ganz <span style=\"color: #ff0000\">rot</span>");
        assert_eq!(line(&[plain("x"), run("ab", |style| style.lift = Lift::Up)], true), "x<sup>ab</sup>");
        let green = |style: &mut Style| (style.marked, style.glow) = (true, Some(Tint([0, 255, 0])));
        assert_eq!(line(&[run("neu", green)], true), "<mark style=\"background: #00ff00\">neu</mark>");
        assert_eq!(line(&[plain("<b>kein Tag</b>")], true), "\\<b>kein Tag\\</b>");
    }

    #[test]
    fn escapes_only_what_would_be_misread() {
        assert_eq!(line(&[plain("3 * 4 = 12, a_b und 5 $")], true), "3 * 4 = 12, a_b und 5 $");
        assert_eq!(line(&[plain("a *b* c")], true), "a \\*b\\* c");
        assert_eq!(line(&[plain("[a](b)")], true), "\\[a\\](b)");
        assert_eq!(guard("# kein Titel".into()), "\\# kein Titel");
        assert_eq!(guard("---".into()), "\\---");
        assert_eq!(guard("- Punkt".into()), "- Punkt");
        assert_eq!(guard("|---|".into()), "\\|---|");
    }

    #[test]
    fn writes_links_and_formulas() {
        let link = |text: &str, to: &str| Run { link: Some(to.into()), ..plain(text) };
        let math = |text: &str| Run { math: true, ..plain(text) };
        assert_eq!(line(&[link("hier", "https://a.de/b (c)")], true), "[hier](https://a.de/b%20%28c%29)");
        assert_eq!(line(&[link("https://a.de", "https://a.de")], true), "https://a.de");
        assert_eq!(line(&[link("Seite", "@{1}")], true), "[[@{1}|Seite]]");
        assert_eq!(line(&[math("a^{2}")], true), "$$a^{2}$$");
        assert_eq!(line(&[plain("Es gilt "), math("a^{2}"), plain(".")], true), "Es gilt $a^{2}$.");
    }

    #[test]
    fn never_loses_letters() {
        for text in ["**", "`a", "$1 und $2", "[[x", "a\\b", "==x==y", "![[bild]]", "~~~", "*a **b* c**", "\\*"] {
            let bold = [run(text, |style| style.bold = true), plain(text)];
            for runs in [&bold[..], &bold[1..]] {
                let seen: String = letters_in(&line(runs, true)).iter().map(|letter| letter.letter).collect();
                let wanted: String = letters_of(runs).iter().map(|letter| letter.letter).collect();
                assert_eq!(seen, wanted, "{text}");
            }
        }
    }
}
