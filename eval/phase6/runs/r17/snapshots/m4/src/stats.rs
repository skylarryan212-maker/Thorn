use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Each driver's results, quickest best lap first, ties broken by driver name.
/// Drivers with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<DriverStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut tyres: HashMap<&str, BTreeSet<Tyre>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.driver).or_default().push(lap.ms);
        if let Some(tyre) = lap.tyre {
            tyres.entry(&lap.driver).or_default().insert(tyre);
        }
    }
    let mut results: Vec<DriverStats> = times
        .into_iter()
        .filter(|(_, ms)| ms.len() >= min_laps)
        .map(|(driver, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            DriverStats {
                driver: driver.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms: median(&mut ms),
                tyres: tyres
                    .get(driver)
                    .map_or_else(Vec::new, |set| set.iter().copied().collect()),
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

/// The median of a non-empty list of times; an even count gives the mean of the
/// two middle times, rounded down.
fn median(ms: &mut [u32]) -> u32 {
    ms.sort_unstable();
    let mid = ms.len() / 2;
    if ms.len() % 2 == 1 {
        ms[mid]
    } else {
        ((u64::from(ms[mid - 1]) + u64::from(ms[mid])) / 2) as u32
    }
}

/// Each driver's results on each tyre it used: drivers in `standings` order, each driver's
/// tyres in the order S, M, H. Empty for laps without tyres.
pub fn tyre_stats(laps: &[Lap]) -> Vec<TyreStats> {
    let mut times: BTreeMap<(&str, Tyre), Vec<u32>> = BTreeMap::new();
    for lap in laps {
        if let Some(tyre) = lap.tyre {
            times.entry((&lap.driver, tyre)).or_default().push(lap.ms);
        }
    }
    let mut out = Vec::new();
    for driver in standings(laps, 1) {
        for tyre in driver.tyres {
            let ms = &times[&(driver.driver.as_str(), tyre)];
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
