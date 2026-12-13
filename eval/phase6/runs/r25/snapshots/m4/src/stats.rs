use std::collections::HashMap;

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Each driver's results, quickest best lap first, ties broken by driver name.
pub fn standings(laps: &[Lap]) -> Vec<DriverStats> {
    let mut by_driver: HashMap<&str, Vec<&Lap>> = HashMap::new();
    for lap in laps {
        by_driver.entry(&lap.driver).or_default().push(lap);
    }
    let mut results: Vec<DriverStats> = by_driver
        .into_iter()
        .map(|(driver, group)| {
            let mut ms: Vec<u32> = group.iter().map(|lap| lap.ms).collect();
            let mut tyres: Vec<Tyre> = group.iter().filter_map(|lap| lap.tyre).collect();
            tyres.sort_unstable();
            tyres.dedup();
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            let laps = ms.len();
            let best_ms = ms.iter().copied().min().unwrap_or(0);
            let mean_ms = (total / laps as u64) as u32;
            ms.sort_unstable();
            DriverStats {
                driver: driver.to_string(),
                laps,
                best_ms,
                mean_ms,
                median_ms: median(&ms),
                tyres,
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

/// Each driver's results on each tyre it used. Drivers come in the order of `standings`, and each
/// driver's tyres in the order soft, medium, hard. Laps without a tyre are left out.
pub fn tyre_standings(laps: &[Lap]) -> Vec<TyreStats> {
    let mut by_driver_and_tyre: HashMap<(&str, Tyre), Vec<u32>> = HashMap::new();
    for lap in laps {
        if let Some(tyre) = lap.tyre {
            by_driver_and_tyre
                .entry((&lap.driver, tyre))
                .or_default()
                .push(lap.ms);
        }
    }
    let mut results = Vec::new();
    for driver in standings(laps) {
        for tyre in driver.tyres {
            let Some(ms) = by_driver_and_tyre.get(&(driver.driver.as_str(), tyre)) else {
                continue;
            };
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            results.push(TyreStats {
                driver: driver.driver.clone(),
                tyre,
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
            });
        }
    }
    results
}

/// Keeps only the drivers with at least `min_laps` laps, in their existing order.
pub fn with_min_laps(results: Vec<DriverStats>, min_laps: usize) -> Vec<DriverStats> {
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
