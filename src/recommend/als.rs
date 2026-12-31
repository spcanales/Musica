//! Hu, Koren & Volinsky (2008), §4, doi:10.1109/ICDM.2008.22.
//! Rows are listening contexts on this device, columns are recordings.
//! Only positive evidence is stored. All unobserved pairs have p=0, c=1.
use rand::{rngs::StdRng, Rng, SeedableRng};

const K: usize = 12;
const LAMBDA: f64 = 0.45;
type Factor = [f64; K];
type Matrix = [Factor; K];
pub(super) type Row = Vec<(usize, f64)>;

fn dot(a: &Factor, b: &Factor) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

// Only the lower triangle is needed in the Cholesky solve.
fn add_outer(a: &mut Matrix, x: &Factor, weight: f64) {
    for i in 0..K {
        for j in 0..=i {
            a[i][j] += weight * x[i] * x[j];
        }
    }
}

fn solve(mut a: Matrix, mut b: Factor) -> Factor {
    for i in 0..K {
        for j in 0..=i {
            let mut value = a[i][j];
            for k in 0..j {
                value -= a[i][k] * a[j][k];
            }
            a[i][j] = if i == j {
                value.sqrt()
            } else {
                value / a[j][j]
            };
        }
        for j in 0..i {
            b[i] -= a[i][j] * b[j];
        }
        b[i] /= a[i][i];
    }
    for i in (0..K).rev() {
        for j in i + 1..K {
            b[i] -= a[j][i] * b[j];
        }
        b[i] /= a[i][i];
    }
    b
}

fn update(rows: &[Row], other: &[Factor]) -> Vec<Factor> {
    // Y'Y + λI includes the baseline confidence for every unobserved item.
    let mut gram = [[0.; K]; K];
    for v in other {
        add_outer(&mut gram, v, 1.);
    }
    for (i, row) in gram.iter_mut().enumerate() {
        row[i] += LAMBDA;
    }
    rows.iter()
        .map(|row| {
            let mut a = gram;
            let mut b = [0.; K];
            for &(j, strength) in row {
                let confidence = 1. + 12. * strength.ln_1p();
                add_outer(&mut a, &other[j], confidence - 1.);
                for (n, x) in b.iter_mut().enumerate() {
                    *x += confidence * other[j][n];
                }
            }
            solve(a, b)
        })
        .collect()
}

// Include item affinity as well as the predicted preference for row zero.
// With few rows and many columns the optimizer can otherwise fit unseen pairs
// almost exactly to zero, including useful neighbours of the playlist.
pub(super) fn scores(rows: &[Row], count: usize) -> Vec<f64> {
    if rows.len() < 2 || rows[0].is_empty() {
        return vec![0.; count];
    }
    let mut columns = vec![Row::new(); count];
    for (i, row) in rows.iter().enumerate() {
        for &(j, value) in row {
            columns[j].push((i, value));
        }
    }
    let mut rng = StdRng::seed_from_u64(2008);
    let mut items: Vec<Factor> = (0..count)
        .map(|_| std::array::from_fn(|_| rng.gen_range(-0.1..0.1)))
        .collect();
    for _ in 0..8 {
        let contexts = update(rows, &items);
        items = update(&columns, &contexts);
    }
    let target = update(&rows[..1], &items)[0];
    let mut center = [0.; K];
    for &(i, w) in &rows[0] {
        for (v, val) in center.iter_mut().zip(items[i]) {
            *v += w * val;
        }
    }
    let norm = dot(&center, &center).sqrt();
    items
        .iter()
        .map(|v| {
            let cosine = dot(&center, v) / (norm * dot(v, v).sqrt()).max(1e-10);
            (0.55 * dot(&target, v) + 0.45 * cosine).clamp(0., 1.)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_preferences_are_not_negative_ratings() {
        let rows = vec![
            vec![(0, 1.), (1, 1.)],
            vec![(0, 2.), (1, 1.), (2, 2.)],
            vec![(1, 2.), (2, 1.)],
            vec![(3, 4.), (4, 5.)],
        ];
        let s = scores(&rows, 6);
        assert!(s[2] > s[3] + 0.1, "{s:?}");
        assert_eq!(s[5], 0.);
        assert_eq!(s, scores(&rows, 6));
        assert_eq!(scores(&rows[..1], 6), vec![0.; 6]);
    }
    #[test]
    fn confidence_raises_prediction_with_fixed_factors() {
        let mut v = [0.; K];
        v[0] = 1.;
        let xs = update(&[vec![(0, 1.)], vec![(0, 5.)]], &[v, v]);
        assert!((0.0..1.).contains(&xs[0][0]));
        assert!(xs[1][0] > xs[0][0]);
    }
}
