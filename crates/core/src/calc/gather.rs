use super::{Fault, Node, Scope, Spot, Value, compare, number_of};

pub struct Many {
    pub rows: Vec<Vec<Value>>,
}

impl Many {
    pub fn of(node: &Node, scope: &dyn Scope) -> Result<Self, Fault> {
        let Node::Area(from, to) = node else { return Ok(Self { rows: vec![vec![node.run(scope)?]] }) };
        if (to.row - from.row + 1) * (to.column - from.column + 1) > 200_000 {
            return Err(Fault::Place);
        }
        let row = |row: usize| (from.column..=to.column).map(|column| scope.cell(Spot { row, column })).collect::<Result<Vec<_>, _>>();
        Ok(Self { rows: (from.row..=to.row).map(row).collect::<Result<_, _>>()? })
    }
}

pub fn gather(parts: &[Node], scope: &dyn Scope) -> Result<Vec<Value>, Fault> {
    let mut out = Vec::new();
    for part in parts {
        out.extend(Many::of(part, scope)?.rows.into_iter().flatten());
    }
    Ok(out)
}

pub fn numbers(parts: &[Node], scope: &dyn Scope) -> Result<Vec<f64>, Fault> {
    let mut out = Vec::new();
    for part in parts {
        let loose = matches!(part, Node::Area(..) | Node::Cell(_));
        for value in Many::of(part, scope)?.rows.into_iter().flatten() {
            match value {
                Value::Number(number) => out.push(number),
                Value::Blank | Value::Truth(_) | Value::Text(_) if loose => {}
                value => out.push(value.number()?),
            }
        }
    }
    Ok(out)
}

pub fn fits(value: &Value, rule: &Value) -> bool {
    let Value::Text(rule) = rule else { return *value != Value::Blank && compare('=', value, rule) };
    let signs = [("<=", '≤'), (">=", '≥'), ("<>", '≠'), ("<", '<'), (">", '>'), ("=", '=')];
    let (sign, rest) = signs.iter().find_map(|(text, sign)| Some((*sign, rule.strip_prefix(text)?))).unwrap_or(('=', rule));
    let wanted = number_of(rest).map_or_else(|| Value::Text(rest.trim().into()), Value::Number);
    let sized = !matches!(sign, '=' | '≠') && value.number().is_err();
    if *value == Value::Blank || sized {
        return false;
    }
    if let (Value::Text(text), Value::Text(wanted), true) = (value, &wanted, rest.contains('*')) {
        return is_like(&text.to_lowercase(), &wanted.to_lowercase()) == (sign != '≠');
    }
    compare(sign, value, &wanted)
}

fn is_like(text: &str, wanted: &str) -> bool {
    let parts: Vec<&str> = wanted.split('*').collect();
    let Some(mut rest) = text.strip_prefix(parts[0]) else { return false };
    let last = parts[parts.len() - 1];
    for part in &parts[1..parts.len() - 1] {
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}
