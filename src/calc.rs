pub struct Game {
    pub name: &'static str,
    /// Degrees per mouse count at sensitivity 1.
    pub yaw: f64,
}

pub const GAMES: [Game; 7] = [
    Game { name: "CS2", yaw: 0.022 },
    Game { name: "Apex Legends", yaw: 0.022 },
    Game { name: "Valorant", yaw: 0.07 },
    Game { name: "Overwatch 2", yaw: 0.0066 },
    Game { name: "Call of Duty", yaw: 0.0066 },
    Game { name: "Rainbow Six Siege", yaw: 0.00572958 },
    Game { name: "Fortnite", yaw: 0.005555 },
];

pub const CANDIDATES: usize = 7;
pub const BLOCKS: usize = 2 * CANDIDATES;
pub const TARGET_DEG: f64 = 1.6;
const BOOTSTRAPS: usize = 1000;
const PERMUTATIONS: usize = 1000;

pub fn cm360(sens: f64, yaw: f64, dpi: f64) -> f64 {
    360.0 / (sens * yaw * dpi) * 2.54
}

pub fn convert(sens: f64, from_yaw: f64, to_yaw: f64) -> f64 {
    sens * from_yaw / to_yaw
}

pub fn parse_positive(text: &str) -> Result<f64, &'static str> {
    match text.trim().replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() && v > 0.0 => Ok(v),
        Ok(_) => Err("sıfırdan büyük, sonlu bir sayı olmalı"),
        Err(_) => Err("geçerli bir sayı gir"),
    }
}

/// Long edge of a bank card (ISO/IEC 7810 ID-1).
pub const CARD_CM: f64 = 8.56;

/// DPI from the raw horizontal counts of a swipe one card long, rounded to 50.
pub fn dpi_from_counts(total_dx: f64) -> Result<u32, &'static str> {
    let dpi = total_dx.abs() / (CARD_CM / 2.54);
    if dpi < 100.0 {
        Err("Ölçülen değer 100 DPI altında. Kartın boyu kadar kaydırıp tekrar dene.")
    } else if dpi > 32000.0 {
        Err("Ölçülen değer 32000 DPI üstünde. Tekrar dene.")
    } else {
        Ok((dpi / 50.0).round() as u32 * 50)
    }
}

pub fn candidate_x(i: usize) -> f64 {
    (i as f64 - 3.0) / 3.0
}

pub fn sens_at(base: f64, x: f64) -> f64 {
    base * x.exp2()
}

/// splitmix64
pub struct Rng(pub u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    /// Fisher-Yates.
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Candidate index per block: a shuffled round followed by its mirror image.
pub fn block_order(rng: &mut Rng) -> [usize; BLOCKS] {
    let mut round: [usize; CANDIDATES] = std::array::from_fn(|i| i);
    rng.shuffle(&mut round);
    std::array::from_fn(|i| round[i.min(BLOCKS - 1 - i)])
}

/// Unit vector (right, up, forward) for a yaw and pitch in degrees.
pub fn direction((yaw, pitch): (f64, f64)) -> [f64; 3] {
    let (sy, cy) = yaw.to_radians().sin_cos();
    let (sp, cp) = pitch.to_radians().sin_cos();
    [cp * sy, sp, cp * cy]
}

pub fn angle_between(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (a, b) = (direction(a), direction(b));
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    // atan2 stays precise for small angles, where acos does not.
    cross.iter().map(|c| c * c).sum::<f64>().sqrt().atan2(dot).to_degrees()
}

/// The direction `dist` degrees away from `from`; bearing 0 is up, 90 is right.
pub fn offset(from: (f64, f64), dist: f64, bearing: f64) -> (f64, f64) {
    let (sd, cd) = dist.to_radians().sin_cos();
    let (sp, cp) = from.1.to_radians().sin_cos();
    let (sb, cb) = bearing.to_radians().sin_cos();
    let sin_pitch = (sp * cd + cp * sd * cb).clamp(-1.0, 1.0);
    let yaw = (sb * sd * cp).atan2(cd - sp * sin_pitch);
    (from.0 + yaw.to_degrees(), sin_pitch.asin().to_degrees())
}

pub fn next_target(rng: &mut Rng, aim: (f64, f64), far: bool) -> (f64, f64) {
    let (lo, hi) = if far { (15.0, 35.0) } else { (3.0, 10.0) };
    // Camera yaw accumulates, so a full turn must still count as facing forward.
    let aim = ((aim.0 + 180.0).rem_euclid(360.0) - 180.0, aim.1);
    for _ in 0..1000 {
        let t = offset(aim, rng.range(lo, hi), rng.range(0.0, 360.0));
        if t.0.abs() <= 30.0 && t.1.abs() <= 12.0 {
            return t;
        }
    }
    // Only reachable if the aim is far outside the target box at spawn time.
    (0.0, 0.0)
}

pub fn difficulty(dist: f64) -> f64 {
    (dist / TARGET_DEG + 1.0).log2()
}

/// (x, score divided by its round's mean) for every block.
pub fn normalized_points(order: &[usize; BLOCKS], scores: &[f64]) -> Vec<(f64, f64)> {
    order
        .chunks(CANDIDATES)
        .zip(scores.chunks(CANDIDATES))
        .flat_map(|(round, scores)| {
            let mean = scores.iter().sum::<f64>() / scores.len() as f64;
            round.iter().zip(scores).map(move |(&c, &s)| (candidate_x(c), s / mean))
        })
        .collect()
}

/// Least squares y = a x² + b x + c, returned as [a, b, c].
fn fit(points: &[(f64, f64)]) -> [f64; 3] {
    let mut s = [0.0; 5];
    let mut t = [0.0; 3];
    for &(x, y) in points {
        for (k, s) in s.iter_mut().enumerate() {
            *s += x.powi(k as i32);
        }
        for (k, t) in t.iter_mut().enumerate() {
            *t += x.powi(k as i32) * y;
        }
    }
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let m = [[s[4], s[3], s[2]], [s[3], s[2], s[1]], [s[2], s[1], s[0]]];
    let rhs = [t[2], t[1], t[0]];
    let d = det(m);
    std::array::from_fn(|col| {
        let mut mc = m;
        for row in 0..3 {
            mc[row][col] = rhs[row];
        }
        det(mc) / d
    })
}

pub fn curve([a, b, c]: [f64; 3], x: f64) -> f64 {
    (a * x + b) * x + c
}

fn residual_sum(points: &[(f64, f64)]) -> f64 {
    let coeffs = fit(points);
    points.iter().map(|&(x, y)| (y - curve(coeffs, x)).powi(2)).sum()
}

/// Permutation test: how often y shuffled within its round fits a parabola as well.
fn p_value(points: &[(f64, f64)], rng: &mut Rng) -> f64 {
    // The tolerance makes ties count despite rounding, so constant data is never significant.
    let limit = residual_sum(points) + 1e-12;
    let mut shuffled = points.to_vec();
    let count = (0..PERMUTATIONS)
        .filter(|_| {
            let mut ys: Vec<f64> = points.iter().map(|p| p.1).collect();
            for round in ys.chunks_mut(CANDIDATES) {
                rng.shuffle(round);
            }
            for (p, y) in shuffled.iter_mut().zip(ys) {
                p.1 = y;
            }
            residual_sum(&shuffled) <= limit
        })
        .count();
    (count + 1) as f64 / (PERMUTATIONS + 1) as f64
}

/// Where the curve is highest on [-1, 1].
fn argmax([a, b, _]: [f64; 3]) -> f64 {
    if a < 0.0 {
        (-b / (2.0 * a)).clamp(-1.0, 1.0)
    } else if b >= 0.0 {
        1.0
    } else {
        -1.0
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Verdict {
    Peak,
    /// -1.0 or 1.0: the end of the tested range where performance is best.
    Edge(f64),
    Flat,
}

pub struct Analysis {
    pub coeffs: [f64; 3],
    pub verdict: Verdict,
    /// Recommended log2 multiple of the current sensitivity.
    pub x: f64,
    /// 10%-90% bootstrap range of the peak, only for `Verdict::Peak`.
    pub interval: Option<(f64, f64)>,
}

pub fn analyze(points: &[(f64, f64)], rng: &mut Rng) -> Analysis {
    let coeffs = fit(points);
    let [a, b, _] = coeffs;
    let residuals: Vec<f64> = points.iter().map(|&(x, y)| y - curve(coeffs, x)).collect();

    let best = argmax(coeffs);
    let mut peaks = Vec::with_capacity(BOOTSTRAPS);
    let mut same_end = 0;
    let mut sample = points.to_vec();
    for _ in 0..BOOTSTRAPS {
        for (s, &(x, _)) in sample.iter_mut().zip(points) {
            s.1 = curve(coeffs, x) + residuals[rng.below(residuals.len())];
        }
        let boot = fit(&sample);
        if boot[0] < 0.0 {
            peaks.push(argmax(boot));
        }
        if argmax(boot) == best {
            same_end += 1;
        }
    }

    let enough = BOOTSTRAPS * 9 / 10;
    let significant = p_value(points, rng) <= 0.05;
    let (verdict, x) = if significant
        && a < 0.0
        && (-b / (2.0 * a)).abs() < 1.0
        && peaks.len() >= enough
    {
        (Verdict::Peak, -b / (2.0 * a))
    } else if significant && best.abs() == 1.0 && same_end >= enough {
        (Verdict::Edge(best), best)
    } else {
        (Verdict::Flat, 0.0)
    };

    let interval = (verdict == Verdict::Peak).then(|| {
        peaks.sort_by(f64::total_cmp);
        let at = |q: f64| peaks[((peaks.len() - 1) as f64 * q).round() as usize];
        (at(0.1), at(0.9))
    });

    Analysis { coeffs, verdict, x, interval }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(f: impl Fn(f64) -> f64, noise: f64, seed: u64) -> Vec<(f64, f64)> {
        let mut rng = Rng(seed);
        (0..14)
            .map(|i| {
                let x = candidate_x(i % CANDIDATES);
                (x, f(x) + rng.range(-noise, noise))
            })
            .collect()
    }

    fn run(p: &[(f64, f64)]) -> Analysis {
        analyze(p, &mut Rng(7))
    }

    #[test]
    fn conversions() {
        let (cs2, val) = (GAMES[0].yaw, GAMES[2].yaw);
        assert!((cm360(1.0, cs2, 800.0) - 51.95).abs() < 0.01);
        assert!((convert(1.0, cs2, val) - 0.3143).abs() < 0.0001);
    }

    #[test]
    fn dpi_from_card_swipe() {
        assert_eq!(dpi_from_counts(2696.0), Ok(800));
        assert_eq!(dpi_from_counts(-2696.0), Ok(800));
        assert_eq!(dpi_from_counts(2750.0), Ok(800));
        assert_eq!(dpi_from_counts(2800.0), Ok(850));
        for bad in [0.0, 300.0, -300.0, 120_000.0] {
            assert!(dpi_from_counts(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn input_parsing() {
        assert_eq!(parse_positive(" 0,35 "), Ok(0.35));
        assert_eq!(parse_positive("1.5"), Ok(1.5));
        for bad in ["", "abc", "0", "-1", "inf", "NaN", "1e999", "1,2,3"] {
            assert!(parse_positive(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn each_candidate_twice_and_second_round_mirrored() {
        for seed in 0..100 {
            let order = block_order(&mut Rng(seed));
            let mut first = order[..CANDIDATES].to_vec();
            first.sort();
            assert_eq!(first, (0..CANDIDATES).collect::<Vec<_>>());
            let mirrored: Vec<_> = order[..CANDIDATES].iter().rev().copied().collect();
            assert_eq!(order[CANDIDATES..], mirrored[..]);
        }
    }

    #[test]
    fn candidates_span_half_to_double() {
        assert_eq!(candidate_x(0), -1.0);
        assert_eq!(candidate_x(3), 0.0);
        assert_eq!(candidate_x(6), 1.0);
        assert_eq!(sens_at(2.0, -1.0), 1.0);
        assert_eq!(sens_at(2.0, 1.0), 4.0);
    }

    #[test]
    fn points_are_normalized_per_round() {
        let order = [0, 1, 2, 3, 4, 5, 6, 6, 5, 4, 3, 2, 1, 0];
        let scores: Vec<f64> = (0..14).map(|i| if i < 7 { 2.0 } else { 5.0 }).collect();
        let p = normalized_points(&order, &scores);
        assert!(p.iter().all(|&(_, y)| (y - 1.0).abs() < 1e-12));
        assert_eq!(p[0].0, -1.0);
        assert_eq!(p[13].0, -1.0);
    }

    #[test]
    fn clean_peak() {
        let a = run(&points(|x| 1.0 - 0.2 * (x - 0.3) * (x - 0.3), 0.0, 1));
        assert_eq!(a.verdict, Verdict::Peak);
        assert!((a.x - 0.3).abs() < 0.01, "{}", a.x);
        let (lo, hi) = a.interval.unwrap();
        assert!((lo - 0.3).abs() < 0.01 && (hi - 0.3).abs() < 0.01);
    }

    #[test]
    fn noisy_peak() {
        for seed in 0..20 {
            let a = run(&points(|x| 1.0 - 0.2 * (x - 0.3) * (x - 0.3), 0.01, seed));
            assert_eq!(a.verdict, Verdict::Peak, "seed {seed}");
            assert!((a.x - 0.3).abs() < 0.15, "seed {seed}: {}", a.x);
            let (lo, hi) = a.interval.unwrap();
            assert!(-1.0 <= lo && lo <= hi && hi <= 1.0);
        }
    }

    #[test]
    fn monotonic_data_is_an_edge() {
        for noise in [0.0, 0.01] {
            for dir in [1.0, -1.0] {
                let a = run(&points(|x| 1.0 + 0.2 * dir * x, noise, 3));
                assert_eq!(a.verdict, Verdict::Edge(dir));
                assert_eq!(a.x, dir);
                assert_eq!(a.interval, None);
            }
        }
    }

    #[test]
    fn constant_data_is_flat() {
        for value in [0.0, 1.0, 1.0 / 3.0] {
            let a = run(&points(|_| value, 0.0, 1));
            assert_eq!(a.verdict, Verdict::Flat);
            assert_eq!(a.x, 0.0);
            assert!(a.coeffs.iter().all(|c| c.is_finite()));
        }
    }

    #[test]
    fn trendless_noise_is_flat() {
        // Rounds disagree by opposite amounts, so there is scatter but no trend.
        let p: Vec<_> = (0..14)
            .map(|i| (candidate_x(i % CANDIDATES), if i < 7 { 1.1 } else { 0.9 }))
            .collect();
        let a = run(&p);
        assert_eq!(a.verdict, Verdict::Flat);
        assert_eq!(a.x, 0.0);
    }

    #[test]
    fn random_noise_is_mostly_flat_and_finite() {
        let flat = (0..500)
            .filter(|&seed| {
                let a = run(&points(|_| 1.0, 0.1, seed));
                assert!(a.x.is_finite() && a.coeffs.iter().all(|c| c.is_finite()));
                a.verdict == Verdict::Flat
            })
            .count();
        println!("random noise: {flat}/500 flat");
        assert!(flat >= 465);
    }

    #[test]
    fn real_peak_is_detected_through_noise() {
        let [mut peak, mut high, mut low, mut flat] = [0; 4];
        for seed in 0..200 {
            match run(&points(|x| 1.0 - 0.2 * (x - 0.3) * (x - 0.3), 0.05, seed)).verdict {
                Verdict::Peak => peak += 1,
                Verdict::Edge(dir) if dir > 0.0 => high += 1,
                Verdict::Edge(_) => low += 1,
                Verdict::Flat => flat += 1,
            }
        }
        println!("peak at 0.3, noise 0.05: {peak} Peak, {high} Edge(+1), {low} Edge(-1), {flat} Flat");
        // The curve spans 0.34 against noise of ±0.05, and its low end is at -1.
        assert!(peak >= 180);
        assert_eq!(low, 0);
    }

    #[test]
    fn angles() {
        assert!((angle_between((0.0, 0.0), (90.0, 0.0)) - 90.0).abs() < 1e-9);
        assert!((angle_between((10.0, 5.0), (10.0, 5.0))).abs() < 1e-9);
        for bearing in [0.0, 45.0, 90.0, 200.0, 315.0] {
            let p = offset((25.0, -10.0), 17.0, bearing);
            assert!((angle_between((25.0, -10.0), p) - 17.0).abs() < 1e-9);
        }
        assert!(offset((0.0, 0.0), 5.0, 0.0).1 > 4.9, "bearing 0 is up");
        assert!(offset((0.0, 0.0), 5.0, 90.0).0 > 4.9, "bearing 90 is right");
    }

    #[test]
    fn targets_stay_in_bounds_and_band() {
        let mut rng = Rng(5);
        let mut aim = (0.0, 0.0);
        for i in 0..10_000 {
            let far = i % 2 == 0;
            let t = next_target(&mut rng, aim, far);
            let d = angle_between(aim, t);
            let (lo, hi) = if far { (15.0, 35.0) } else { (3.0, 10.0) };
            assert!(t.0.abs() <= 30.0 && t.1.abs() <= 12.0, "{t:?}");
            assert!(d >= lo - 1e-9 && d <= hi + 1e-9, "{d} from {aim:?}");
            // A hit can leave the aim anywhere inside the target.
            aim = offset(t, rng.range(0.0, TARGET_DEG / 2.0), rng.range(0.0, 360.0));
        }
    }

    #[test]
    fn difficulty_is_fitts_id() {
        assert!((difficulty(TARGET_DEG) - 1.0).abs() < 1e-12);
        assert!((difficulty(3.0 * TARGET_DEG) - 2.0).abs() < 1e-12);
    }
}
