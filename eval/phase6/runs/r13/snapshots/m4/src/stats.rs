use std::collections::HashMap;

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Each driver's results, quickest best lap first, ties broken by driver name.
pub fn standings(laps: &[Lap]) -> Vec<DriverStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut used: HashMap<&str, Vec<Tyre>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.driver).or_default().push(lap.ms);
        if let Some(tyre) = lap.tyre {
            let tyres = used.entry(&lap.driver).or_default();
            if !tyres.contains(&tyre) {
                tyres.push(tyre);
            }
        }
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
                tyres: {
                    let mut tyres = used.get(driver).cloned().unwrap_or_default();
                    tyres.sort();
                    tyres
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

/// Each driver's results on each tyre it used: drivers in the order of `standings`, each driver's
/// tyres in the order S, M, H. Empty for a file without tyres.
pub fn tyre_standings(laps: &[Lap]) -> Vec<TyreStats> {
    let mut out = Vec::new();
    for driver in standings(laps) {
        for tyre in Tyre::ALL {
            let ms: Vec<u64> = laps
                .iter()
                .filter(|lap| lap.driver == driver.driver && lap.tyre == Some(tyre))
                .map(|lap| u64::from(lap.ms))
                .collect();
            if ms.is_empty() {
                continue;
            }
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
