use std::collections::HashMap;

use crate::model::{CarStats, Lap, Tyre, TyreStats};

/// Each car's results, quickest best lap first, ties broken by car name.
/// Cars with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<CarStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut tyres: HashMap<&str, Vec<Tyre>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.car).or_default().push(lap.ms);
        if let Some(tyre) = lap.tyre {
            let used = tyres.entry(&lap.car).or_default();
            if !used.contains(&tyre) {
                used.push(tyre);
            }
        }
    }
    let mut results: Vec<CarStats> = times
        .into_iter()
        .filter(|(_, ms)| ms.len() >= min_laps)
        .map(|(car, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            ms.sort_unstable();
            CarStats {
                car: car.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms: median(&ms),
                tyres: {
                    let mut used = tyres.get(car).cloned().unwrap_or_default();
                    used.sort();
                    used
                },
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}

/// The median of sorted, non-empty times; for an even count the mean of the
/// two middle times, rounded down.
pub fn median(sorted: &[u32]) -> u32 {
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        ((u64::from(sorted[mid - 1]) + u64::from(sorted[mid])) / 2) as u32
    }
}

/// Each car's results on each tyre it used, cars in the order of `standings`
/// and each car's tyres in the order S, M, H. Empty for a file without tyres.
pub fn tyre_standings(laps: &[Lap]) -> Vec<TyreStats> {
    let mut out = Vec::new();
    for car in standings(laps, 1) {
        for tyre in Tyre::ALL {
            let ms: Vec<u32> = laps
                .iter()
                .filter(|lap| lap.car == car.car && lap.tyre == Some(tyre))
                .map(|lap| lap.ms)
                .collect();
            if ms.is_empty() {
                continue;
            }
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            out.push(TyreStats {
                car: car.car.clone(),
                tyre,
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
            });
        }
    }
    out
}
