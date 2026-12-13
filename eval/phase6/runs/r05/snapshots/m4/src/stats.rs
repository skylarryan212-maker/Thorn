use std::collections::HashMap;

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Drops the drivers with fewer than `min_laps` laps; the order is kept, so the
/// first driver left is the leader.
pub fn at_least(results: Vec<DriverStats>, min_laps: usize) -> Vec<DriverStats> {
    results.into_iter().filter(|r| r.laps >= min_laps).collect()
}

/// Each driver's results, quickest best lap first, ties broken by driver name.
pub fn standings(laps: &[Lap]) -> Vec<DriverStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.driver).or_default().push(lap.ms);
    }
    let mut results: Vec<DriverStats> = times
        .into_iter()
        .map(|(driver, ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            let mut sorted = ms.clone();
            sorted.sort_unstable();
            let mid = sorted.len() / 2;
            let median_ms = if sorted.len() % 2 == 1 {
                sorted[mid]
            } else {
                ((u64::from(sorted[mid - 1]) + u64::from(sorted[mid])) / 2) as u32
            };
            DriverStats {
                driver: driver.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms,
                tyres: tyres_used(laps, driver),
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

fn tyres_used(laps: &[Lap], driver: &str) -> Vec<Tyre> {
    Tyre::ALL
        .into_iter()
        .filter(|&t| laps.iter().any(|l| l.driver == driver && l.tyre == Some(t)))
        .collect()
}

/// Each driver's results on each tyre it used. Drivers are in the order of `standings`,
/// each driver's tyres in the order S, M, H.
pub fn tyre_standings(laps: &[Lap]) -> Vec<TyreStats> {
    let mut out = Vec::new();
    for driver in standings(laps) {
        for &tyre in &driver.tyres {
            let ms: Vec<u64> = laps
                .iter()
                .filter(|l| l.driver == driver.driver && l.tyre == Some(tyre))
                .map(|l| u64::from(l.ms))
                .collect();
            out.push(TyreStats {
                driver: driver.driver.clone(),
                tyre,
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0) as u32,
                mean_ms: (ms.iter().sum::<u64>() / ms.len() as u64) as u32,
            });
        }
    }
    out
}
