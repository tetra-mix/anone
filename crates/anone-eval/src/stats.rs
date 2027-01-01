use crate::dice::Dice;

const DRAWS: usize = 10_000;

pub fn mean(all: &[f64]) -> f64 {
    all.iter().sum::<f64>() / all.len().max(1) as f64
}

/// How much better `a` is than `b` in the same cases, and the range that it lies in 95 times out of 100.
pub fn difference(a: &[f64], b: &[f64]) -> (f64, f64, f64) {
    assert_eq!(a.len(), b.len(), "they are the same cases");
    let each: Vec<f64> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    let mut dice = Dice::new(1, 1);
    let mut means: Vec<f64> =
        (0..DRAWS).map(|_| mean(&(0..each.len()).map(|_| each[dice.up_to(each.len())]).collect::<Vec<_>>())).collect();
    means.sort_by(f64::total_cmp);
    (mean(&each), means[DRAWS / 40], means[DRAWS - DRAWS / 40])
}
