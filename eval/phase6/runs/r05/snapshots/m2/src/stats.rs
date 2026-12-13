use std::collections::HashMap;

use crate::model::{CarStats, Lap};

/// Drops the cars with fewer than `min_laps` laps; the order is kept, so the
/// first car left is the leader.
pub fn at_least(results: Vec<CarStats>, min_laps: usize) -> Vec<CarStats> {
    results.into_iter().filter(|r| r.laps >= min_laps).collect()
}

/// Each car's results, quickest best lap first, ties broken by car name.
pub fn standings(laps: &[Lap]) -> Vec<CarStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.car).or_default().push(lap.ms);
    }
    let mut results: Vec<CarStats> = times
        .into_iter()
        .map(|(car, ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            let mut sorted = ms.clone();
            sorted.sort_unstable();
            let mid = sorted.len() / 2;
            let median_ms = if sorted.len() % 2 == 1 {
                sorted[mid]
            } else {
                ((u64::from(sorted[mid - 1]) + u64::from(sorted[mid])) / 2) as u32
            };
            CarStats {
                car: car.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms,
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}
