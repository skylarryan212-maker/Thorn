use std::collections::HashMap;

use crate::model::{CarStats, Lap};

/// Each car's results, quickest best lap first, ties broken by car name.
pub fn standings(laps: &[Lap]) -> Vec<CarStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.car).or_default().push(lap.ms);
    }
    let mut results: Vec<CarStats> = times
        .into_iter()
        .map(|(car, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            let laps = ms.len();
            let best_ms = ms.iter().copied().min().unwrap_or(0);
            let mean_ms = (total / laps as u64) as u32;
            ms.sort_unstable();
            CarStats {
                car: car.to_string(),
                laps,
                best_ms,
                mean_ms,
                median_ms: median(&ms),
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}

/// Keeps only the cars with at least `min_laps` laps, in their existing order.
pub fn with_min_laps(results: Vec<CarStats>, min_laps: usize) -> Vec<CarStats> {
    results.into_iter().filter(|r| r.laps >= min_laps).collect()
}

/// The median of sorted, non-empty lap times. For an even count it is the mean of the
/// two middle times, rounded down.
fn median(sorted: &[u32]) -> u32 {
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        ((u64::from(sorted[middle - 1]) + u64::from(sorted[middle])) / 2) as u32
    }
}
