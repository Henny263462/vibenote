use super::gather::{Many, fits, gather, numbers};
use super::{Done, Fault, Node, Scope, Value};

pub const NAMES: &[(&str, &str, u8, u8)] = &[
    ("sum", "summe", 1, 99),
    ("average", "mittelwert mittel mean avg durchschnitt", 1, 99),
    ("min", "minimum", 1, 99),
    ("max", "maximum", 1, 99),
    ("count", "anzahl", 1, 99),
    ("counta", "anzahl2", 1, 99),
    ("median", "", 1, 99),
    ("product", "produkt", 1, 99),
    ("stdev", "stabw standardabweichung", 1, 99),
    ("var", "varianz variance", 1, 99),
    ("gcd", "ggt", 1, 99),
    ("lcm", "kgv", 1, 99),
    ("concat", "verketten textkette concatenate", 1, 99),
    ("and", "und", 1, 99),
    ("or", "oder", 1, 99),
    ("not", "nicht", 1, 1),
    ("if", "wenn", 2, 3),
    ("iferror", "wennfehler", 2, 2),
    ("countif", "zählenwenn zaehlenwenn", 2, 2),
    ("sumif", "summewenn", 2, 3),
    ("averageif", "mittelwertwenn", 2, 3),
    ("vlookup", "sverweis", 3, 4),
    ("sqrt", "wurzel", 1, 1),
    ("root", "nwurzel", 2, 2),
    ("cbrt", "", 1, 1),
    ("power", "potenz pow", 2, 2),
    ("mod", "rest", 2, 2),
    ("abs", "betrag", 1, 1),
    ("sign", "vorzeichen", 1, 1),
    ("round", "runden", 1, 2),
    ("roundup", "aufrunden", 1, 2),
    ("rounddown", "abrunden", 1, 2),
    ("floor", "", 1, 1),
    ("ceil", "ceiling", 1, 1),
    ("int", "ganzzahl", 1, 1),
    ("fact", "fakultät", 1, 1),
    ("binom", "kombinationen ncr", 2, 2),
    ("exp", "", 1, 1),
    ("ln", "", 1, 1),
    ("log", "lg", 1, 2),
    ("ld", "lb", 1, 1),
    ("sin", "", 1, 1),
    ("cos", "", 1, 1),
    ("tan", "", 1, 1),
    ("asin", "arcsin", 1, 1),
    ("acos", "arccos", 1, 1),
    ("atan", "arctan", 1, 1),
    ("sinh", "", 1, 1),
    ("cosh", "", 1, 1),
    ("tanh", "", 1, 1),
    ("rad", "bogenmass", 1, 1),
    ("deg", "grad", 1, 1),
    ("len", "länge", 1, 1),
    ("upper", "gross", 1, 1),
    ("lower", "klein", 1, 1),
    ("left", "links", 1, 2),
    ("right", "rechts", 1, 2),
    ("today", "heute", 0, 0),
];

pub fn known(name: &str) -> Option<&'static str> {
    find(name).map(|entry| entry.0)
}

fn find(name: &str) -> Option<&'static (&'static str, &'static str, u8, u8)> {
    NAMES.iter().find(|(own, others, ..)| *own == name || others.split(' ').any(|other| other == name && !name.is_empty()))
}

pub fn leads(name: &str) -> bool {
    let own = known(name).unwrap_or_default();
    ["sqrt", "cbrt", "abs", "exp", "ln", "log", "ld", "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh"].contains(&own)
}

pub fn takes_many(name: &str) -> bool {
    find(name).is_some_and(|entry| entry.3 > 1)
}

pub fn call(name: &str, parts: &[Node], scope: &dyn Scope) -> Done {
    let (_, _, least, most) = find(name).ok_or(Fault::Name)?;
    if parts.len() < *least as usize || parts.len() > *most as usize {
        return Err(Fault::Syntax);
    }
    let one = |index: usize| parts.get(index).map_or(Ok(Value::Blank), |part| part.run(scope));
    let number = |index: usize| one(index)?.number();
    let all = || numbers(parts, scope);
    let texts = |index: usize| Ok(one(index)?.text());
    let truths =
        || gather(parts, scope).and_then(|all| all.iter().filter(|value| **value != Value::Blank).map(Value::truth).collect::<Result<Vec<_>, _>>());
    Ok(Value::Number(match name {
        "sum" => all()?.iter().sum(),
        "product" => all()?.iter().product(),
        "min" => all()?.into_iter().reduce(f64::min).unwrap_or(0.),
        "max" => all()?.into_iter().reduce(f64::max).unwrap_or(0.),
        "average" => mean(&all()?)?,
        "median" => middle(all()?)?,
        "var" => spread(&all()?)?,
        "stdev" => spread(&all()?)?.sqrt(),
        "count" => all()?.len() as f64,
        "counta" => gather(parts, scope)?.iter().filter(|value| **value != Value::Blank).count() as f64,
        "gcd" => all()?.into_iter().fold(0., shared),
        "lcm" => all()?.into_iter().reduce(|a, b| if a == 0. || b == 0. { 0. } else { (a * b).abs() / shared(a, b) }).unwrap_or(0.),
        "concat" => return Ok(Value::Text(gather(parts, scope)?.iter().map(Value::text).collect())),
        "and" => return Ok(Value::Truth(truths()?.into_iter().all(|truth| truth))),
        "or" => return Ok(Value::Truth(truths()?.into_iter().any(|truth| truth))),
        "not" => return Ok(Value::Truth(!one(0)?.truth()?)),
        "if" => {
            return if one(0)?.truth()? {
                one(1)
            } else if parts.len() > 2 {
                one(2)
            } else {
                Ok(Value::Truth(false))
            };
        }
        "iferror" => return one(0).or_else(|_| one(1)),
        "countif" => {
            let rule = one(1)?;
            gather(&parts[..1], scope)?.iter().filter(|value| fits(value, &rule)).count() as f64
        }
        "sumif" => picked(parts, scope)?.iter().sum(),
        "averageif" => mean(&picked(parts, scope)?)?,
        "vlookup" => return look(parts, scope),
        "sqrt" => root(number(0)?, 2.)?,
        "cbrt" => number(0)?.cbrt(),
        "root" => root(number(1)?, number(0)?)?,
        "power" => number(0)?.powf(number(1)?),
        "mod" if number(1)? == 0. => return Err(Fault::Divide),
        "mod" => number(0)?.rem_euclid(number(1)?),
        "abs" => number(0)?.abs(),
        "sign" => number(0)?.partial_cmp(&0.).map_or(0., |order| order as i8 as f64),
        "round" => step(number(0)?, number(1)?, f64::round),
        "roundup" => step(number(0)?, number(1)?, |value| value.abs().ceil().copysign(value)),
        "rounddown" => step(number(0)?, number(1)?, f64::trunc),
        "floor" | "int" => number(0)?.floor(),
        "ceil" => number(0)?.ceil(),
        "fact" => falling(number(0)?)?,
        "binom" => {
            let (whole, part) = (number(0)?, number(1)?);
            if part > whole { 0. } else { (falling(whole)? / falling(part)? / falling(whole - part)?).round() }
        }
        "exp" => number(0)?.exp(),
        "ln" => number(0)?.ln(),
        "ld" => number(0)?.log2(),
        "log" => {
            if parts.len() > 1 {
                number(0)?.ln() / number(1)?.ln()
            } else {
                number(0)?.log10()
            }
        }
        "sin" => number(0)?.sin(),
        "cos" => number(0)?.cos(),
        "tan" => number(0)?.tan(),
        "asin" => number(0)?.asin(),
        "acos" => number(0)?.acos(),
        "atan" => number(0)?.atan(),
        "sinh" => number(0)?.sinh(),
        "cosh" => number(0)?.cosh(),
        "tanh" => number(0)?.tanh(),
        "rad" => number(0)?.to_radians(),
        "deg" => number(0)?.to_degrees(),
        "len" => texts(0)?.chars().count() as f64,
        "upper" => return Ok(Value::Text(texts(0)?.to_uppercase())),
        "lower" => return Ok(Value::Text(texts(0)?.to_lowercase())),
        "left" | "right" => {
            let (text, count) = (texts(0)?, if parts.len() > 1 { number(1)?.max(0.) as usize } else { 1 });
            let skip = if name == "left" { 0 } else { text.chars().count().saturating_sub(count) };
            return Ok(Value::Text(text.chars().skip(skip).take(count).collect()));
        }
        _ => return Ok(Value::Text(crate::day())),
    }))
}

fn picked(parts: &[Node], scope: &dyn Scope) -> Result<Vec<f64>, Fault> {
    let (seen, rule) = (gather(&parts[..1], scope)?, parts[1].run(scope)?);
    let taken = gather(&parts[if parts.len() > 2 { 2 } else { 0 }..][..1], scope)?;
    let pairs = seen.iter().zip(&taken).filter(|(seen, taken)| fits(seen, &rule) && **taken != Value::Blank);
    pairs.map(|(_, taken)| taken.number()).collect()
}

fn look(parts: &[Node], scope: &dyn Scope) -> Done {
    let (wanted, column) = (parts[0].run(scope)?, parts[2].run(scope)?.number()? as usize);
    let Many { rows } = Many::of(&parts[1], scope)?;
    let row = rows.into_iter().find(|row| row.first().is_some_and(|first| super::compare('=', first, &wanted)));
    row.ok_or(Fault::Value)?.into_iter().nth(column.wrapping_sub(1)).ok_or(Fault::Place)
}

fn mean(all: &[f64]) -> Result<f64, Fault> {
    if all.is_empty() { Err(Fault::Divide) } else { Ok(all.iter().sum::<f64>() / all.len() as f64) }
}

fn middle(mut all: Vec<f64>) -> Result<f64, Fault> {
    all.sort_by(f64::total_cmp);
    let half = all.len() / 2;
    mean(if all.is_empty() {
        &[]
    } else if all.len() % 2 == 1 {
        &all[half..=half]
    } else {
        &all[half - 1..=half]
    })
}

fn spread(all: &[f64]) -> Result<f64, Fault> {
    let mean = mean(all)?;
    if all.len() < 2 { Err(Fault::Divide) } else { Ok(all.iter().map(|one| (one - mean).powi(2)).sum::<f64>() / (all.len() - 1) as f64) }
}

fn shared(a: f64, b: f64) -> f64 {
    let (mut a, mut b) = (a.abs().trunc(), b.abs().trunc());
    while b > 0. {
        (a, b) = (b, a % b);
    }
    a
}

fn root(value: f64, grade: f64) -> Result<f64, Fault> {
    match () {
        _ if grade == 0. => Err(Fault::Divide),
        _ if value < 0. && grade.rem_euclid(2.) == 1. => Ok(-(-value).powf(1. / grade)),
        _ if value < 0. => Err(Fault::Value),
        _ if grade == 2. => Ok(value.sqrt()),
        _ => Ok(value.powf(1. / grade)),
    }
}

fn step(value: f64, digits: f64, way: fn(f64) -> f64) -> f64 {
    let scale = 10_f64.powi(digits as i32);
    let near = (value * scale * 1e6).round() / 1e6;
    way(near) / scale
}

fn falling(value: f64) -> Result<f64, Fault> {
    if value < 0. || value.fract() != 0. || value > 170. {
        return Err(Fault::Value);
    }
    Ok((1..=value as u64).map(|one| one as f64).product())
}
