use std::collections::HashMap;

use crate::model::{DriverStats, Lap, Tyre, TyreStats};

/// Each driver's results, quickest best lap first, ties broken by driver name.
/// Drivers with fewer than `min_laps` laps are left out.
pub fn standings(laps: &[Lap], min_laps: usize) -> Vec<DriverStats> {
    let mut own_laps: HashMap<&str, Vec<&Lap>> = HashMap::new();
    for lap in laps {
        own_laps.entry(&lap.driver).or_default().push(lap);
    }
    let mut results: Vec<DriverStats> = own_laps
        .into_iter()
        .filter(|(_, own)| own.len() >= min_laps)
        .map(|(driver, own)| {
            let mut ms: Vec<u32> = own.iter().map(|lap| lap.ms).collect();
            let tyres = Tyre::ALL
                .into_iter()
                .filter(|tyre| own.iter().any(|lap| lap.tyre == Some(*tyre)))
                .collect();
            DriverStats {
                driver: driver.to_string(),
                laps: ms.len(),
                best_ms: best(&ms),
                mean_ms: mean(&ms),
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

/// Each driver's results on each tyre it used. Drivers come in the order of `standings`, and each
/// driver's tyres in the order soft, medium, hard. Files without tyres give no results.
pub fn tyre_results(laps: &[Lap]) -> Vec<TyreStats> {
    let mut results = Vec::new();
    for driver in standings(laps, 1) {
        for &tyre in &driver.tyres {
            let ms: Vec<u32> = laps
                .iter()
                .filter(|lap| lap.driver == driver.driver && lap.tyre == Some(tyre))
                .map(|lap| lap.ms)
                .collect();
            results.push(TyreStats {
                driver: driver.driver.clone(),
                tyre,
                laps: ms.len(),
                best_ms: best(&ms),
                mean_ms: mean(&ms),
            });
        }
    }
    results
}

/// The quickest time; `ms` must not be empty.
fn best(ms: &[u32]) -> u32 {
    ms.iter().copied().min().unwrap_or(0)
}

/// The mean time rounded down; `ms` must not be empty.
fn mean(ms: &[u32]) -> u32 {
    let total: u64 = ms.iter().map(|&t| u64::from(t)).sum();
    (total / ms.len() as u64) as u32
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

    fn lap(driver: &str, number: u32, ms: u32) -> Lap {
        Lap {
            driver: driver.to_string(),
            number,
            ms,
            tyre: None,
        }
    }

    fn lap_on(driver: &str, number: u32, ms: u32, tyre: Tyre) -> Lap {
        Lap {
            tyre: Some(tyre),
            ..lap(driver, number, ms)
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
    fn min_laps_leaves_out_drivers_with_fewer_laps() {
        let laps = [
            lap("Ace", 1, 69000),
            lap("Bolt", 1, 70000),
            lap("Bolt", 2, 71000),
        ];
        let all = standings(&laps, 1);
        assert_eq!(
            all.iter().map(|r| r.driver.as_str()).collect::<Vec<_>>(),
            ["Ace", "Bolt"]
        );
        let two = standings(&laps, 2);
        assert_eq!(
            two.iter().map(|r| r.driver.as_str()).collect::<Vec<_>>(),
            ["Bolt"]
        );
        assert!(standings(&laps, 3).is_empty());
    }

    #[test]
    fn tyres_are_listed_in_soft_medium_hard_order() {
        let laps = [
            lap_on("Vega", 1, 73200, Tyre::Medium),
            lap_on("Vega", 2, 71425, Tyre::Soft),
            lap_on("Vega", 3, 72120, Tyre::Hard),
        ];
        let results = standings(&laps, 1);
        assert_eq!(results[0].tyres, [Tyre::Soft, Tyre::Medium, Tyre::Hard]);
        assert_eq!(
            standings(&[lap("Ace", 1, 69000)], 1)[0].tyres,
            Vec::<Tyre>::new()
        );
    }

    #[test]
    fn tyre_results_group_each_driver_by_tyre() {
        let laps = [
            lap_on("Comet", 1, 73010, Tyre::Soft),
            lap_on("Vega", 1, 73200, Tyre::Medium),
            lap_on("Vega", 2, 71425, Tyre::Soft),
            lap_on("Comet", 2, 72460, Tyre::Soft),
            lap_on("Vega", 3, 72120, Tyre::Hard),
            lap_on("Comet", 3, 72190, Tyre::Medium),
            lap_on("Vega", 4, 71900, Tyre::Soft),
        ];
        let stats = |driver: &str, tyre, laps, best_ms, mean_ms| TyreStats {
            driver: driver.to_string(),
            tyre,
            laps,
            best_ms,
            mean_ms,
        };
        assert_eq!(
            tyre_results(&laps),
            [
                stats("Vega", Tyre::Soft, 2, 71425, 71662),
                stats("Vega", Tyre::Medium, 1, 73200, 73200),
                stats("Vega", Tyre::Hard, 1, 72120, 72120),
                stats("Comet", Tyre::Soft, 2, 72460, 72735),
                stats("Comet", Tyre::Medium, 1, 72190, 72190),
            ]
        );
    }

    #[test]
    fn tyre_results_are_empty_without_tyres() {
        assert!(tyre_results(&[lap("Ace", 1, 69000)]).is_empty());
    }
}
