use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{CarStats, Lap, Tyre, TyreStats};

/// Each car's results, quickest best lap first, ties broken by car name.
/// Cars with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<CarStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut tyres: HashMap<&str, BTreeSet<Tyre>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.car).or_default().push(lap.ms);
        if let Some(tyre) = lap.tyre {
            tyres.entry(&lap.car).or_default().insert(tyre);
        }
    }
    let mut results: Vec<CarStats> = times
        .into_iter()
        .filter(|(_, ms)| ms.len() >= min_laps)
        .map(|(car, mut ms)| {
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            CarStats {
                car: car.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms: median(&mut ms),
                tyres: tyres
                    .get(car)
                    .map_or_else(Vec::new, |set| set.iter().copied().collect()),
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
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

/// Each car's results on each tyre it used: cars in `standings` order, each car's
/// tyres in the order S, M, H. Empty for laps without tyres.
pub fn tyre_stats(laps: &[Lap]) -> Vec<TyreStats> {
    let mut times: BTreeMap<(&str, Tyre), Vec<u32>> = BTreeMap::new();
    for lap in laps {
        if let Some(tyre) = lap.tyre {
            times.entry((&lap.car, tyre)).or_default().push(lap.ms);
        }
    }
    let mut out = Vec::new();
    for car in standings(laps, 1) {
        for tyre in car.tyres {
            let ms = &times[&(car.car.as_str(), tyre)];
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
