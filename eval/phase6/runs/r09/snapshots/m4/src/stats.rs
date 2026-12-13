use std::collections::HashMap;

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Each driver's results, quickest best lap first, ties broken by driver name.
/// Drivers with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<DriverStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut tyres: HashMap<&str, Vec<Tyre>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.driver).or_default().push(lap.ms);
        if let Some(tyre) = lap.tyre {
            let used = tyres.entry(&lap.driver).or_default();
            if !used.contains(&tyre) {
                used.push(tyre);
            }
        }
    }
    let mut results: Vec<DriverStats> = times
        .into_iter()
        .filter(|(_, ms)| ms.len() >= min_laps)
        .map(|(driver, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            ms.sort_unstable();
            DriverStats {
                driver: driver.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms: median(&ms),
                tyres: {
                    let mut used = tyres.get(driver).cloned().unwrap_or_default();
                    used.sort();
                    used
                },
            }
        })
        .collect();
    results.sort_by(|a, b| {
        a.best_ms
            .cmp(&b.best_ms)
            .then_with(|| a.driver.cmp(&b.driver))
    });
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

/// Each driver's results on each tyre it used, drivers in the order of `standings`
/// and each driver's tyres in the order S, M, H. Empty for a file without tyres.
pub fn tyre_standings(laps: &[Lap]) -> Vec<TyreStats> {
    let mut out = Vec::new();
    for driver in standings(laps, 1) {
        for tyre in Tyre::ALL {
            let ms: Vec<u32> = laps
                .iter()
                .filter(|lap| lap.driver == driver.driver && lap.tyre == Some(tyre))
                .map(|lap| lap.ms)
                .collect();
            if ms.is_empty() {
                continue;
            }
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            out.push(TyreStats {
                driver: driver.driver.clone(),
                tyre,
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
            });
        }
    }
    out
}
