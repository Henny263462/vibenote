use super::Grid;
use crate::calc::{Done, Fault, Node, Scope, Spot, Value, comma, number_of, parse};
use crate::markdown::pieces;
use std::collections::HashMap;

pub struct Work {
    pub values: Vec<Vec<Done>>,
}

struct Seen<'a>(&'a [Vec<Done>]);

impl Scope for Seen<'_> {
    fn name(&self, _: &str) -> Option<Value> {
        None
    }

    fn cell(&self, spot: Spot) -> Done {
        self.0.get(spot.row).and_then(|row| row.get(spot.column)).cloned().unwrap_or(Ok(Value::Blank))
    }
}

pub fn value_of(text: &str) -> Value {
    let text: String = pieces(text).iter().filter(|piece| !piece.mark).map(|piece| &text[piece.range.clone()]).collect();
    match text.trim() {
        "" => Value::Blank,
        text if ["TRUE", "WAHR"].contains(&text) => Value::Truth(true),
        text if ["FALSE", "FALSCH"].contains(&text) => Value::Truth(false),
        text if comma() && thousands(text) => value_of(&text.replace('.', "")),
        text => number_of(text).map_or_else(|| Value::Text(text.into()), Value::Number),
    }
}

fn thousands(text: &str) -> bool {
    let digits = text.trim_matches(|letter: char| !letter.is_ascii_digit());
    digits.split_once('.').is_some_and(|(front, back)| {
        (1..=3).contains(&front.len())
            && !front.starts_with('0')
            && back.len() == 3
            && (front.to_string() + back).bytes().all(|byte| byte.is_ascii_digit())
    })
}

impl Work {
    pub fn new(grid: &Grid) -> Self {
        let mut formulas: HashMap<Spot, Node> = HashMap::new();
        let mut values: Vec<Vec<Done>> = Vec::with_capacity(grid.rows.len());
        for (row, cells) in grid.rows.iter().enumerate() {
            let mut line = Vec::with_capacity(cells.len());
            for (column, cell) in cells.iter().enumerate() {
                let spot = Spot { row, column };
                line.push(if !grid.is_formula(spot) {
                    Ok(value_of(cell))
                } else {
                    match parse(&cell[1..].replace("\\|", "|")) {
                        Ok(node) => {
                            formulas.insert(spot, node);
                            Err(Fault::Loop)
                        }
                        Err(_) if cell.contains("#REF!") => Err(Fault::Place),
                        Err(fault) => Err(fault),
                    }
                });
            }
            values.push(line);
        }
        for spot in order(&formulas) {
            let value = formulas[&spot].run(&Seen(&values));
            values[spot.row][spot.column] = value;
        }
        Self { values }
    }

    pub fn at(&self, spot: Spot) -> Done {
        Seen(&self.values).cell(spot)
    }
}

fn order(formulas: &HashMap<Spot, Node>) -> Vec<Spot> {
    let mut starts: Vec<Spot> = formulas.keys().copied().collect();
    starts.sort();
    let needs = |spot: &Spot| {
        let mut areas = Vec::new();
        formulas[spot].areas(&mut areas);
        let mut out: Vec<Spot> = Vec::new();
        for (from, to) in areas {
            let inside = |spot: &&Spot| (from.row..=to.row).contains(&spot.row) && (from.column..=to.column).contains(&spot.column);
            if from == to {
                out.extend(formulas.contains_key(&from).then_some(from));
            } else {
                out.extend(starts.iter().filter(inside));
            }
        }
        out
    };
    let (mut done, mut out): (HashMap<Spot, bool>, Vec<Spot>) = (HashMap::new(), Vec::new());
    for start in &starts {
        if done.contains_key(start) {
            continue;
        }
        done.insert(*start, false);
        let mut stack = vec![(*start, needs(start), false)];
        while let Some((spot, wants, looped)) = stack.last_mut() {
            let Some(next) = wants.pop() else {
                let (spot, looped) = (*spot, *looped);
                stack.pop();
                done.insert(spot, true);
                if !looped {
                    out.push(spot);
                }
                continue;
            };
            match done.get(&next) {
                Some(true) => {}
                Some(false) => *looped = true,
                None => {
                    done.insert(next, false);
                    let wants = needs(&next);
                    stack.push((next, wants, false));
                }
            }
        }
    }
    out
}
