type Spot = [f32; 2];

pub fn turned(spots: &[Spot], angle: f32) -> Vec<Spot> {
    if angle == 0. {
        return spots.to_vec();
    }
    let side = |axis: usize, best: fn(f32, f32) -> f32| spots.iter().map(|spot| spot[axis]).reduce(best).unwrap_or(0.);
    let middle = [(side(0, f32::min) + side(0, f32::max)) / 2., (side(1, f32::min) + side(1, f32::max)) / 2.];
    about(spots, middle, angle)
}

fn about(spots: &[Spot], middle: Spot, angle: f32) -> Vec<Spot> {
    let (sin, cos) = angle.sin_cos();
    let turn = |spot: &Spot| {
        let (x, y) = (spot[0] - middle[0], spot[1] - middle[1]);
        [middle[0] + x * cos - y * sin, middle[1] + x * sin + y * cos]
    };
    spots.iter().map(turn).collect()
}

pub fn bent(spots: &[Spot]) -> Vec<Spot> {
    if spots.len() < 3 {
        return spots.to_vec();
    }
    let mut out = vec![spots[0]];
    for index in 0..spots.len() - 1 {
        let pick = |place: isize| spots[place.clamp(0, spots.len() as isize - 1) as usize];
        let [a, b, c, d] = [-1, 0, 1, 2].map(|step| pick(index as isize + step));
        for step in 1..=10 {
            let t = step as f32 / 10.;
            let blend = |axis: usize| {
                let (a, b, c, d) = (a[axis], b[axis], c[axis], d[axis]);
                0.5 * (2. * b + (c - a) * t + (2. * a - 5. * b + 4. * c - d) * t * t + (3. * b - a - 3. * c + d) * t * t * t)
            };
            out.push([blend(0), blend(1)]);
        }
    }
    out
}

pub fn hatch(spots: &[Spot], gap: f32, flat: bool) -> Vec<Vec<Spot>> {
    let angle = if flat { 0. } else { std::f32::consts::FRAC_PI_4 };
    let shape = about(spots, [0., 0.], angle);
    let side = |best: fn(f32, f32) -> f32| shape.iter().map(|spot| spot[1]).reduce(best).unwrap_or(0.);
    let (top, bottom) = (side(f32::min), side(f32::max));
    let gap = gap.max((bottom - top) / 400.);
    let mut lines = Vec::new();
    let mut y = top + gap * 0.6;
    while y < bottom {
        let mut cuts: Vec<f32> = shape
            .windows(2)
            .filter(|pair| (pair[0][1] <= y) != (pair[1][1] <= y))
            .map(|pair| pair[0][0] + (y - pair[0][1]) / (pair[1][1] - pair[0][1]) * (pair[1][0] - pair[0][0]))
            .collect();
        cuts.sort_by(f32::total_cmp);
        lines.extend(cuts.as_chunks::<2>().0.iter().map(|cut| about(&[[cut[0], y], [cut[1], y]], [0., 0.], -angle)));
        y += gap;
    }
    lines
}
