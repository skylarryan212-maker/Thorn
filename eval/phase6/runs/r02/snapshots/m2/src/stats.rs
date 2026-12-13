use std::collections::HashMap;

use crate::model::{CarStats, Lap};

/// Each car's results, quickest best lap first, ties broken by car name.
/// Cars with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<CarStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.car).or_default().push(lap.ms);
    }
    let mut results: Vec<CarStats> = times
        .into_iter()
        .map(|(car, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            ms.sort_unstable();
            let mid = ms.len() / 2;
            let median_ms = if ms.len() % 2 == 1 {
                ms[mid]
            } else {
                ((u64::from(ms[mid - 1]) + u64::from(ms[mid])) / 2) as u32
            };
            CarStats {
                car: car.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms,
            }
        })
        .filter(|stats| stats.laps >= min_laps)
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}
