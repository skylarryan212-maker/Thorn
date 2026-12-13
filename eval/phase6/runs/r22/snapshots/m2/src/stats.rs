use std::collections::HashMap;

use crate::model::{CarStats, Lap};

/// Each car with at least `min_laps` laps, quickest best lap first, ties broken by car name.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<CarStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.car).or_default().push(lap.ms);
    }
    let mut results: Vec<CarStats> = times
        .into_iter()
        .filter(|(_, ms)| ms.len() >= min_laps)
        .map(|(car, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            CarStats {
                car: car.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms: median(&mut ms),
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}

/// The middle lap time once sorted; for an even count, the mean of the two middle
/// times rounded down. Sorts `ms` in place. Requires at least one time.
fn median(ms: &mut [u32]) -> u32 {
    ms.sort_unstable();
    let mid = ms.len() / 2;
    if ms.len() % 2 == 1 {
        ms[mid]
    } else {
        ((u64::from(ms[mid - 1]) + u64::from(ms[mid])) / 2) as u32
    }
}
