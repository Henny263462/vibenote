const SPARE: f32 = 0.4;

pub fn cuts(blocks: &[(f32, f32)], ink: &[(f32, f32)], top: f32, bottom: f32, high: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut start = top;
    while bottom - start > high + 0.5 {
        let least = start + high * (1. - SPARE);
        let limit = start + high;
        let whole: Vec<_> = blocks.iter().chain(ink).copied().collect();
        start = gap(&whole, least, limit).or_else(|| gap(blocks, least, limit)).unwrap_or(limit);
        out.push(start);
    }
    out
}

fn gap(blocks: &[(f32, f32)], least: f32, limit: f32) -> Option<f32> {
    let mut at = limit;
    while at >= least {
        let hit = blocks.iter().filter(|(top, bottom)| *top + 0.01 < at && at < *bottom - 0.01).map(|(top, _)| *top).reduce(f32::min);
        match hit {
            Some(top) => at = top,
            None => return Some(at),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_between_blocks() {
        let rows: Vec<(f32, f32)> = (0..30).map(|row| (row as f32 * 24., row as f32 * 24. + 24.)).collect();
        assert_eq!(cuts(&rows, &[], 0., 720., 250.), [240., 480.]);
        assert_eq!(cuts(&rows, &[], 0., 240., 250.), Vec::<f32>::new());
    }

    #[test]
    fn keeps_pictures_whole_and_ink_if_it_can() {
        assert_eq!(cuts(&[(80., 140.)], &[], 0., 150., 100.), [80.]);
        assert_eq!(cuts(&[], &[(90., 120.)], 0., 150., 100.), [90.]);
        assert_eq!(cuts(&[(0., 95.)], &[(20., 120.)], 0., 150., 100.), [100.]);
        assert_eq!(cuts(&[(0., 400.)], &[], 0., 250., 100.), [100., 200.]);
    }
}
