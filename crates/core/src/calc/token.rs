use super::funcs::takes_many;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Number(f64),
    Text(String),
    Name(String),
    Sign(char),
}

struct Frame {
    many: bool,
    parted: bool,
}

pub fn tokens(text: &str) -> Option<Vec<Token>> {
    let letters: Vec<char> = text.chars().collect();
    let (mut out, mut frames, mut at): (Vec<Token>, Vec<Frame>, usize) = (Vec::new(), Vec::new(), 0);
    let digit = |at: usize| letters.get(at).is_some_and(char::is_ascii_digit);
    while at < letters.len() {
        let letter = letters[at];
        let next = letters.get(at + 1).copied().unwrap_or(' ');
        let whole = frames.last().is_none_or(|frame| !frame.many || frame.parted);
        if letter.is_whitespace() || letter == '€' {
            at += 1;
        } else if digit(at) || matches!(letter, '.' | ',') && digit(at + 1) && !matches!(out.last(), Some(Token::Number(_))) && whole {
            let start = at;
            let mut dotted = false;
            while digit(at) || !dotted && digit(at + 1) && (letters[at..].first() == Some(&'.') || whole && letters[at..].first() == Some(&',')) {
                dotted |= !digit(at);
                at += 1;
            }
            if matches!(letters.get(at), Some('e' | 'E')) && (digit(at + 1) || matches!(letters.get(at + 1), Some('-' | '+')) && digit(at + 2)) {
                at += 2;
                while digit(at) {
                    at += 1;
                }
            }
            let number: String = letters[start..at].iter().collect::<String>().replace(',', ".");
            out.push(Token::Number(number.parse().ok()?));
        } else if letter == '"' {
            let end = at + 1 + letters[at + 1..].iter().position(|letter| *letter == '"')?;
            out.push(Token::Text(letters[at + 1..end].iter().collect()));
            at = end + 1;
        } else if matches!(letter, 'x' | 'X')
            && matches!(out.last(), Some(Token::Number(_)))
            && first_after(&letters, at + 1).is_some_and(|next| next.is_ascii_digit())
        {
            out.push(Token::Sign('*'));
            at += 1;
        } else if letter.is_alphabetic() || letter == '$' && next.is_alphanumeric() {
            let start = at;
            while letters.get(at).is_some_and(|letter| letter.is_alphanumeric() && !matches!(letter, '²' | '³') || matches!(letter, '_' | '$')) {
                at += 1;
            }
            out.push(Token::Name(letters[start..at].iter().collect::<String>().to_lowercase()));
        } else {
            let (sign, long) = sign(letter, next)?;
            match sign {
                '(' => {
                    let many = matches!(out.last(), Some(Token::Name(name)) if takes_many(name));
                    frames.push(Frame { many, parted: is_parted(&letters[at + 1..]) });
                }
                ')' => drop(frames.pop()),
                _ => {}
            }
            out.push(Token::Sign(sign));
            at += long;
        }
    }
    Some(out)
}

fn first_after(letters: &[char], at: usize) -> Option<char> {
    letters[at..].iter().copied().find(|letter| !letter.is_whitespace())
}

fn is_parted(letters: &[char]) -> bool {
    let mut depth = 0;
    for letter in letters {
        match letter {
            '(' => depth += 1,
            ')' if depth == 0 => return false,
            ')' => depth -= 1,
            ';' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

fn sign(letter: char, next: char) -> Option<(char, usize)> {
    Some(match (letter, next) {
        ('<', '=') => ('≤', 2),
        ('>', '=') => ('≥', 2),
        ('<', '>') | ('!', '=') => ('≠', 2),
        ('*', '*') => ('^', 2),
        ('·' | '×' | '∙' | '⋅' | '*', _) => ('*', 1),
        ('÷' | '/', _) => ('/', 1),
        ('−' | '–' | '-', _) => ('-', 1),
        ('[' | '{' | '(', _) => ('(', 1),
        (']' | '}' | ')', _) => (')', 1),
        ('+' | '^' | '&' | '=' | '<' | '>' | '≤' | '≥' | '≠' | '!' | '%' | '°' | '²' | '³' | '√' | ':' | ',' | ';', _) => (letter, 1),
        _ => return None,
    })
}
