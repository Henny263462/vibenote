use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};
use std::time::{Duration, Instant};

const FINE: usize = 6000;
const TIME: Duration = Duration::from_millis(60);

#[derive(Clone, Debug, PartialEq)]
pub struct Hunk {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

fn same(one: impl Iterator<Item = char>, two: impl Iterator<Item = char>) -> usize {
    one.zip(two).take_while(|(one, two)| one == two).map(|(one, _)| one.len_utf8()).sum()
}

pub fn hunks(old: &str, new: &str) -> Vec<Hunk> {
    if old == new {
        return Vec::new();
    }
    let start = same(old.chars(), new.chars());
    let (old, new) = (&old[start..], &new[start..]);
    let tail = same(old.chars().rev(), new.chars().rev());
    let (old, new) = (&old[..old.len() - tail], &new[..new.len() - tail]);
    if old.is_empty() || new.is_empty() {
        return vec![Hunk { start, end: start + old.len(), text: new.into() }];
    }
    let parts = |text: &str| -> Vec<String> {
        if old.len() + new.len() < FINE { text.chars().map(String::from).collect() } else { text.split_inclusive('\n').map(String::from).collect() }
    };
    let (before, after) = (parts(old), parts(new));
    let places: Vec<usize> = std::iter::once(0)
        .chain(before.iter().scan(0, |at, part| {
            *at += part.len();
            Some(*at)
        }))
        .collect();
    let steps = capture_diff_slices_deadline(Algorithm::Myers, &before, &after, Some(Instant::now() + TIME));
    let changed = steps.into_iter().filter(|step| step.tag() != DiffTag::Equal);
    let hunk = |step: similar::DiffOp| Hunk {
        start: start + places[step.old_range().start],
        end: start + places[step.old_range().end],
        text: after[step.new_range()].concat(),
    };
    changed.map(hunk).collect()
}

pub fn merge(base: &str, mine: &str, theirs: &str) -> String {
    if mine == base || mine == theirs {
        return theirs.into();
    }
    if theirs == base {
        return mine.into();
    }
    let both = [hunks(base, mine), hunks(base, theirs)];
    let mut cuts: Vec<usize> = both.iter().flatten().flat_map(|hunk| [hunk.start, hunk.end]).chain([0, base.len()]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = String::with_capacity(mine.len().max(theirs.len()));
    for (index, cut) in cuts.iter().enumerate() {
        both.iter().flatten().filter(|hunk| hunk.start == *cut).for_each(|hunk| out.push_str(&hunk.text));
        let Some(next) = cuts.get(index + 1) else { break };
        if !both.iter().flatten().any(|hunk| hunk.start <= *cut && *next <= hunk.end) {
            out.push_str(&base[*cut..*next]);
        }
    }
    out
}

pub fn shifted(at: usize, hunks: &[Hunk]) -> usize {
    let mut by = 0_isize;
    for hunk in hunks {
        if at <= hunk.start {
            break;
        }
        if at < hunk.end {
            return (hunk.start as isize + by) as usize + hunk.text.len();
        }
        by += hunk.text.len() as isize - (hunk.end - hunk.start) as isize;
    }
    (at as isize + by) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_both_changes() {
        assert_eq!(merge("Der Hund läuft.", "Der große Hund läuft.", "Der Hund läuft schnell."), "Der große Hund läuft schnell.");
        assert_eq!(merge("eins\nzwei\ndrei\n", "eins\ndrei\n", "eins\nzwei\ndrei\nvier\n"), "eins\ndrei\nvier\n");
        assert_eq!(merge("abcX", "abc", "abcXY"), "abcY");
        assert_eq!(merge("abc", "abc", "x"), "x");
        assert_eq!(merge("abc", "", "abcd"), "d");
        assert_eq!(merge("ä😀ö", "ä😀😀ö", "ß😀ö"), "ß😀😀ö");
    }

    #[test]
    fn carries_a_place_along() {
        let steps = hunks("Hallo Welt", "Na, Hallo liebe Welt");
        assert_eq!(shifted(0, &steps), 0);
        assert_eq!(shifted(10, &steps), "Na, Hallo liebe Welt".len());
        assert_eq!(shifted(7, &hunks("Hallo Welt", "Hallo ")), 6);
        assert_eq!(shifted(6, &hunks("Hallo Welt", "Hallo du Welt")), 6);
    }

    #[test]
    fn applies_its_own_hunks() {
        let (old, new) = ("Zeile eins\nZeile zwei\n".repeat(400), "Zeile zwei\nneu\n".repeat(500));
        assert_eq!(merge(&old, &old, &new), new);
        assert_eq!(merge(&old, &(old.clone() + "mehr\n"), &(String::from("vorne\n") + &old)), format!("vorne\n{old}mehr\n"));
    }
}
