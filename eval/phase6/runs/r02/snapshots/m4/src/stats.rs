use std::collections::{BTreeSet, HashMap};

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Each driver's results, quickest best lap first, ties broken by driver name.
/// Drivers with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<DriverStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut used: HashMap<&str, BTreeSet<Tyre>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.driver).or_default().push(lap.ms);
        let tyres = used.entry(&lap.driver).or_default();
        tyres.extend(lap.tyre);
    }
    let mut results: Vec<DriverStats> = times
        .into_iter()
        .map(|(driver, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            ms.sort_unstable();
            let mid = ms.len() / 2;
            let median_ms = if ms.len() % 2 == 1 {
                ms[mid]
            } else {
                ((u64::from(ms[mid - 1]) + u64::from(ms[mid])) / 2) as u32
            };
            DriverStats {
                driver: driver.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms,
                tyres: used[driver].iter().copied().collect(),
            }
        })
        .filter(|stats| stats.laps >= min_laps)
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.driver.cmp(&b.driver)));
    results
}

/// Each driver's results on each tyre it used. Drivers are in `standings` order and each
/// driver's tyres in the order S, M, H. A file without tyres gives nothing.
pub fn tyre_stats(laps: &[Lap]) -> Vec<TyreStats> {
    let mut times: HashMap<(&str, Tyre), Vec<u32>> = HashMap::new();
    for lap in laps {
        if let Some(tyre) = lap.tyre {
            times.entry((&lap.driver, tyre)).or_default().push(lap.ms);
        }
    }
    let mut rows = Vec::new();
    for driver in standings(laps, 1) {
        for tyre in driver.tyres {
            let ms = &times[&(driver.driver.as_str(), tyre)];
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            rows.push(TyreStats {
                driver: driver.driver.clone(),
                tyre,
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
            });
        }
    }
    rows
}
