use std::collections::HashMap;

use crate::model::{CarStats, Lap, Tyre, TyreStats};

/// Each car's results, quickest best lap first, ties broken by car name.
pub fn standings(laps: &[Lap]) -> Vec<CarStats> {
    let mut by_car: HashMap<&str, Vec<&Lap>> = HashMap::new();
    for lap in laps {
        by_car.entry(&lap.car).or_default().push(lap);
    }
    let mut results: Vec<CarStats> = by_car
        .into_iter()
        .map(|(car, group)| {
            let mut ms: Vec<u32> = group.iter().map(|lap| lap.ms).collect();
            let mut tyres: Vec<Tyre> = group.iter().filter_map(|lap| lap.tyre).collect();
            tyres.sort_unstable();
            tyres.dedup();
            let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
            let laps = ms.len();
            let best_ms = ms.iter().copied().min().unwrap_or(0);
            let mean_ms = (total / laps as u64) as u32;
            ms.sort_unstable();
            CarStats {
                car: car.to_string(),
                laps,
                best_ms,
                mean_ms,
                median_ms: median(&ms),
                tyres,
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}

/// Each car's results on each tyre it used. Cars come in the order of `standings`, and each
/// car's tyres in the order soft, medium, hard. Laps without a tyre are left out.
pub fn tyre_standings(laps: &[Lap]) -> Vec<TyreStats> {
    let mut by_car_and_tyre: HashMap<(&str, Tyre), Vec<u32>> = HashMap::new();
    for lap in laps {
        if let Some(tyre) = lap.tyre {
            by_car_and_tyre
                .entry((&lap.car, tyre))
                .or_default()
                .push(lap.ms);
        }
    }
    let mut results = Vec::new();
    for car in standings(laps) {
        for tyre in car.tyres {
            let Some(ms) = by_car_and_tyre.get(&(car.car.as_str(), tyre)) else {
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

/// Keeps only the cars with at least `min_laps` laps, in their existing order.
pub fn with_min_laps(results: Vec<CarStats>, min_laps: usize) -> Vec<CarStats> {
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
