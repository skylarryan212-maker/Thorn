use std::collections::HashMap;

use crate::model::{CarStats, Lap};

/// Each car's results, quickest best lap first, ties broken by car name.
/// Cars with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<CarStats> {
    let mut times: HashMap<&str, Vec<u32>> = HashMap::new();
    for lap in laps {
        times.entry(&lap.car).or_default().push(lap.ms);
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
            }
        })
        .collect();
    results.sort_by(|a, b| a.best_ms.cmp(&b.best_ms).then_with(|| a.car.cmp(&b.car)));
    results
}

/// The middle lap time; for an even count, the mean of the two middle times,
/// rounded down. Sorts `ms` in place. `ms` must not be empty.
fn median(ms: &mut [u32]) -> u32 {
    ms.sort_unstable();
    let middle = ms.len() / 2;
    if ms.len() % 2 == 1 {
        ms[middle]
    } else {
        ((u64::from(ms[middle - 1]) + u64::from(ms[middle])) / 2) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lap(car: &str, number: u32, ms: u32) -> Lap {
        Lap {
            car: car.to_string(),
            number,
            ms,
        }
    }

    #[test]
    fn median_of_odd_count_is_middle_time() {
        assert_eq!(median(&mut [72120, 71425, 73200]), 72120);
        assert_eq!(median(&mut [5]), 5);
    }

    #[test]
    fn median_of_even_count_rounds_down() {
        assert_eq!(median(&mut [70001, 70002]), 70001);
        assert_eq!(median(&mut [70000, 70600, 70500, 70700]), 70550);
        assert_eq!(median(&mut [86_400_000, 86_400_000]), 86_400_000);
    }

    #[test]
    fn min_laps_leaves_out_cars_with_fewer_laps() {
        let laps = [
            lap("Ace", 1, 69000),
            lap("Bolt", 1, 70000),
            lap("Bolt", 2, 71000),
        ];
        let all = standings(&laps, 1);
        assert_eq!(
            all.iter().map(|r| r.car.as_str()).collect::<Vec<_>>(),
            ["Ace", "Bolt"]
        );
        let two = standings(&laps, 2);
        assert_eq!(
            two.iter().map(|r| r.car.as_str()).collect::<Vec<_>>(),
            ["Bolt"]
        );
        assert!(standings(&laps, 3).is_empty());
    }
}
