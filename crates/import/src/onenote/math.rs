use super::symbols::{command, function, plain};
use onenote_parser::contents::MathObjectType as Kind;

pub const OPEN: char = '\u{fdd0}';
pub const NEXT: char = '\u{fdee}';
pub const CLOSE: char = '\u{fdef}';

#[derive(Clone, Copy, Debug, Default)]
pub struct Sign {
    pub kind: Kind,
    pub mark: Option<char>,
    pub right: Option<char>,
    pub split: Option<char>,
    pub columns: usize,
}

pub fn latex(text: &str, signs: &[Sign]) -> String {
    let letters: Vec<char> = text.chars().filter(|letter| *letter != '\u{2061}' && *letter != '\u{200b}').collect();
    let mut reader = Reader { letters: &letters, signs: signs.iter(), at: 0 };
    let mut out = String::new();
    while reader.at < letters.len() {
        out.push_str(&reader.part());
        reader.at += 1;
    }
    tidy(&out)
}

struct Reader<'a> {
    letters: &'a [char],
    signs: std::slice::Iter<'a, Sign>,
    at: usize,
}

impl Reader<'_> {
    fn part(&mut self) -> String {
        let mut out = String::new();
        while let Some(letter) = self.letters.get(self.at).copied() {
            match letter {
                OPEN => {
                    self.at += 1;
                    let sign = self.signs.next().copied().unwrap_or_default();
                    let mut parts = vec![self.part()];
                    while self.letters.get(self.at) == Some(&NEXT) {
                        self.at += 1;
                        parts.push(self.part());
                    }
                    self.at += 1;
                    add(&mut out, &build(sign, &parts));
                }
                NEXT | CLOSE => break,
                letter if letter.is_ascii_alphabetic() => {
                    let word: String = self.letters[self.at..].iter().take_while(|letter| letter.is_ascii_alphabetic()).collect();
                    self.at += word.len();
                    let text = if word.len() == 1 { word } else { function(&word).unwrap_or_else(|| format!("\\mathrm{{{word}}}")) };
                    add(&mut out, &text);
                }
                letter => {
                    self.at += 1;
                    add(&mut out, &single(letter));
                }
            }
        }
        tidy(&out)
    }
}

fn single(letter: char) -> String {
    match letter {
        ' ' | '\u{a0}' | '\u{2002}'..='\u{200a}' | '\u{205f}' => "\\ ".into(),
        '#' | '%' | '_' | '{' | '}' | '$' => format!("\\{letter}"),
        '&' | '\\' | '~' | '^' | '`' => String::new(),
        letter if letter.is_control() => String::new(),
        letter => command(letter).map_or_else(|| plain(letter), |name| format!("\\{name}")),
    }
}

fn add(out: &mut String, next: &str) {
    let named = out.rsplit_once('\\').is_some_and(|(_, name)| !name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphabetic()));
    if named && next.starts_with(|letter: char| letter.is_ascii_alphabetic()) {
        out.push(' ');
    }
    out.push_str(next);
}

fn tidy(text: &str) -> String {
    let mut text = text;
    loop {
        let shorter = text.trim().strip_prefix("\\ ").unwrap_or(text.trim());
        let shorter = shorter.strip_suffix("\\ ").or_else(|| shorter.strip_suffix('\\')).unwrap_or(shorter);
        if shorter.len() == text.len() {
            return text.into();
        }
        text = shorter;
    }
}

fn base(text: &str) -> String {
    match text.chars().count() {
        1 => text.into(),
        _ => format!("{{{text}}}"),
    }
}

fn index(mark: char, text: Option<&String>) -> String {
    text.filter(|text| !text.is_empty()).map(|text| format!("{mark}{{{text}}}")).unwrap_or_default()
}

fn fence(mark: Option<char>) -> String {
    match mark {
        None => ".".into(),
        Some('{') => "\\{".into(),
        Some('}') => "\\}".into(),
        Some('‖' | '∥') => "\\|".into(),
        Some('⟨' | '〈') => "\\langle".into(),
        Some('⟩' | '〉') => "\\rangle".into(),
        Some('⌈') => "\\lceil".into(),
        Some('⌉') => "\\rceil".into(),
        Some('⌊') => "\\lfloor".into(),
        Some('⌋') => "\\rfloor".into(),
        Some(mark) if "()[]|/".contains(mark) => mark.into(),
        Some(_) => ".".into(),
    }
}

fn build(sign: Sign, parts: &[String]) -> String {
    let empty = String::new();
    let part = |index: usize| parts.get(index).unwrap_or(&empty);
    let (first, second) = (part(0), part(1));
    let rows = |columns: usize| parts.chunks(columns.max(1)).map(|row| row.join(" & ")).collect::<Vec<_>>().join(" \\\\ ");
    match sign.kind {
        Kind::Box if sign.mark == Some('⬚') => String::new(),
        Kind::Fraction => format!("\\frac{{{first}}}{{{second}}}"),
        Kind::SlashedFraction => format!("{{{first}}}/{{{second}}}"),
        Kind::Superscript => format!("{}{}", base(first), index('^', Some(second))),
        Kind::Subscript => format!("{}{}", base(first), index('_', Some(second))),
        Kind::SubSup => format!("{}{}{}", base(first), index('_', Some(second)), index('^', parts.get(2))),
        Kind::LeftSubSup => format!("{{}}{}{}{}", index('_', Some(first)), index('^', Some(second)), base(part(2))),
        Kind::Nary => {
            let mark = sign.mark.unwrap_or('∫');
            let name = command(mark).map_or_else(|| mark.to_string(), |name| format!("\\{name}"));
            format!("{name}{}{} {}", index('_', Some(first)), index('^', Some(second)), part(2))
        }
        Kind::Radical if parts.len() < 2 => format!("\\sqrt{{{first}}}"),
        Kind::Radical if first.is_empty() => format!("\\sqrt{{{second}}}"),
        Kind::Radical => format!("\\sqrt[{first}]{{{second}}}"),
        Kind::Brackets => format!("\\left{} {first} \\right{}", fence(sign.mark), fence(sign.right)),
        Kind::BracketsWithSeps => {
            let split = format!(" {} ", sign.split.unwrap_or('|'));
            format!("\\left{} {} \\right{}", fence(sign.mark), parts.join(&split), fence(sign.right))
        }
        Kind::Matrix => format!("\\begin{{matrix}} {} \\end{{matrix}}", rows(sign.columns)),
        Kind::EquationArray => format!("\\begin{{aligned}} {} \\end{{aligned}}", rows(1)),
        Kind::Stack => format!("\\begin{{matrix}} {} \\end{{matrix}}", rows(1)),
        Kind::FunctionApply => format!("{first} {second}"),
        Kind::LowerLimit if first.starts_with('\\') => format!("{first}{}", index('_', Some(second))),
        Kind::LowerLimit => format!("\\underset{{{second}}}{{{first}}}"),
        Kind::UpperLimit => format!("\\overset{{{second}}}{{{first}}}"),
        Kind::Accent => format!("{}{{{first}}}", accent(sign.mark)),
        Kind::Overbar => format!("\\overline{{{first}}}"),
        Kind::Underbar => format!("\\underline{{{first}}}"),
        Kind::BoxedFormula => format!("\\boxed{{{first}}}"),
        Kind::StretchStack if sign.mark == Some('⏞') => format!("\\overbrace{{{first}}}"),
        Kind::StretchStack if sign.mark == Some('⏟') => format!("\\underbrace{{{first}}}"),
        _ => parts.concat(),
    }
}

fn accent(mark: Option<char>) -> &'static str {
    match mark {
        Some('\u{300}' | '`') => "\\grave",
        Some('\u{301}' | '´') => "\\acute",
        Some('\u{303}' | '~') => "\\tilde",
        Some('\u{304}' | '\u{305}' | '¯') => "\\bar",
        Some('\u{306}') => "\\breve",
        Some('\u{307}' | '˙') => "\\dot",
        Some('\u{308}' | '¨') => "\\ddot",
        Some('\u{30c}') => "\\check",
        Some('\u{20d7}' | '\u{20d1}' | '→') => "\\vec",
        _ => "\\hat",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(kind: Kind, mark: char) -> Sign {
        Sign { kind, mark: Some(mark), ..Sign::default() }
    }

    #[test]
    fn writes_fractions_powers_and_sums() {
        let text = "\u{fdd0}𝑎\u{fdee}2\u{fdef}+\u{fdd0}1\u{fdee}𝑘\u{fdef}";
        assert_eq!(latex(text, &[sign(Kind::Superscript, '^'), sign(Kind::Fraction, '/')]), "a^{2}+\\frac{1}{k}");
        let sum = "\u{fdd0}𝑘=0\u{fdee}𝑛 \u{fdee}𝛼𝑥\u{fdef}";
        assert_eq!(latex(sum, &[sign(Kind::Nary, '∑')]), "\\sum_{k=0}^{n} \\alpha x");
    }

    #[test]
    fn writes_nested_brackets_and_matrices() {
        let bars = Sign { right: Some('|'), ..sign(Kind::Brackets, '|') };
        let grid = Sign { columns: 2, ..sign(Kind::Matrix, '■') };
        let text = "\u{fdd0}\u{fdd0}𝑎\u{fdee}𝑏\u{fdee}𝑐\u{fdee}𝑑\u{fdef}\u{fdef}=0";
        assert_eq!(latex(text, &[bars, grid]), "\\left| \\begin{matrix} a & b \\\\ c & d \\end{matrix} \\right|=0");
    }

    #[test]
    fn knows_functions_and_drops_empty_boxes() {
        let call = sign(Kind::FunctionApply, '\u{2061}');
        assert_eq!(latex("2\u{fdd0}cos\u{fdee}𝜃\u{fdef}", &[call]), "2\\cos \\theta");
        assert_eq!(latex("\u{fdd0}Type equation here.\u{fdef}", &[sign(Kind::Box, '⬚')]), "");
        assert_eq!(latex("𝐶∈ℝ", &[]), "C\\in\\mathbb{R}");
    }

    #[test]
    fn survives_broken_marks() {
        assert_eq!(latex("a\u{fdef}b\u{fdd0}c", &[]), "abc");
        assert_eq!(latex("", &[]), "");
    }
}
