use std::collections::HashMap;

use crate::model::{CarStats, Lap, Tyre, TyreStats};

/// Each car with at least `min_laps` laps, quickest best lap first, ties broken by car name.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<CarStats> {
    let mut by_car: HashMap<&str, Vec<&Lap>> = HashMap::new();
    for lap in laps {
        by_car.entry(&lap.car).or_default().push(lap);
    }
    let mut results: Vec<CarStats> = by_car
        .into_iter()
        .filter(|(_, own)| own.len() >= min_laps)
        .map(|(car, own)| {
            let mut ms: Vec<u32> = own.iter().map(|lap| lap.ms).collect();
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            let mut tyres: Vec<Tyre> = own.iter().filter_map(|lap| lap.tyre).collect();
            tyres.sort();
            tyres.dedup();
            CarStats {
                car: car.to_string(),
                laps: ms.len(),
                best_ms: ms.iter().copied().min().unwrap_or(0),
                mean_ms: (total / ms.len() as u64) as u32,
                median_ms: median(&mut ms),
                tyres,
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}

/// Each car's results on each tyre it used, in the order of `standings` (all cars), and
/// for each car in the order soft, medium, hard. Laps without a tyre are ignored.
pub fn tyre_stats(laps: &[Lap]) -> Vec<TyreStats> {
    let mut by_tyre: HashMap<(String, Tyre), Vec<u32>> = HashMap::new();
    for lap in laps {
        if let Some(tyre) = lap.tyre {
            by_tyre
                .entry((lap.car.clone(), tyre))
                .or_default()
                .push(lap.ms);
        }
    }
    let mut results = Vec::new();
    for car in standings(laps, 1) {
        for tyre in Tyre::ALL {
            let Some(ms) = by_tyre.get(&(car.car.clone(), tyre)) else {
                continue;
            };
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            results.push(TyreStats {
                car: car.car.clone(),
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
