use std::collections::HashMap;

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Each driver with at least `min_laps` laps, quickest best lap first, ties broken by driver name.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<DriverStats> {
    let mut by_driver: HashMap<&str, Vec<&Lap>> = HashMap::new();
    for lap in laps {
        by_driver.entry(&lap.driver).or_default().push(lap);
    }
    let mut results: Vec<DriverStats> = by_driver
        .into_iter()
        .filter(|(_, own)| own.len() >= min_laps)
        .map(|(driver, own)| {
            let mut ms: Vec<u32> = own.iter().map(|lap| lap.ms).collect();
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            let mut tyres: Vec<Tyre> = own.iter().filter_map(|lap| lap.tyre).collect();
            tyres.sort();
            tyres.dedup();
            DriverStats {
                driver: driver.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms: median(&mut ms),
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

/// Each driver's results on each tyre it used, in the order of `standings` (all drivers), and
/// for each driver in the order soft, medium, hard. Laps without a tyre are ignored.
pub fn tyre_stats(laps: &[Lap]) -> Vec<TyreStats> {
    let mut by_tyre: HashMap<(String, Tyre), Vec<u32>> = HashMap::new();
    for lap in laps {
        if let Some(tyre) = lap.tyre {
            by_tyre
                .entry((lap.driver.clone(), tyre))
                .or_default()
                .push(lap.ms);
        }
    }
    let mut results = Vec::new();
    for driver in standings(laps, 1) {
        for tyre in Tyre::ALL {
            let Some(ms) = by_tyre.get(&(driver.driver.clone(), tyre)) else {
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
