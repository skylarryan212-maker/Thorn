use crate::model::{DriverStats, Lap, LapsError, Result, TyreStats};
use crate::timefmt::{clock, gap};

pub fn summary(file_name: &str, results: &[DriverStats]) -> String {
    let rows: Vec<String> = results
        .iter()
        .map(|r| {
            let tyres: Vec<String> = r
                .tyres
                .iter()
                .map(|tyre| json_string(&tyre.letter().to_string()))
                .collect();
            format!(
                "{{\"driver\":{},\"laps\":{},\"best_ms\":{},\"mean_ms\":{},\"median_ms\":{},\"tyres\":[{}]}}",
                json_string(&r.driver),
                r.laps,
                r.best_ms,
                r.mean_ms,
                r.median_ms,
                tyres.join(",")
            )
        })
        .collect();
    format!(
        "{{\"file\":{},\"results\":[{}]}}",
        json_string(file_name),
        rows.join(",")
    )
}

pub fn table(results: &[DriverStats]) -> String {
    let mut lines = vec![format!(
        "{:>3} {:<12} {:>4} {:>8} {:>8} {:>8} {:>8}",
        "POS", "DRIVER", "LAPS", "BEST", "MEAN", "MEDIAN", "GAP"
    )];
    let leader_ms = results.first().map_or(0, |leader| leader.best_ms);
    for (index, r) in results.iter().enumerate() {
        let delta = if index == 0 {
            "-".to_string()
        } else {
            gap(r.best_ms - leader_ms)
        };
        lines.push(format!(
            "{:>3} {:<12} {:>4} {:>8} {:>8} {:>8} {:>8}",
            index + 1,
            r.driver,
            r.laps,
            clock(r.best_ms),
            clock(r.mean_ms),
            clock(r.median_ms),
            delta
        ));
    }
    lines.join("\n")
}

pub fn driver_report(laps: &[Lap], driver: &str) -> Result<String> {
    let own: Vec<&Lap> = laps.iter().filter(|lap| lap.driver == driver).collect();
    let best_ms = own
        .iter()
        .map(|lap| lap.ms)
        .min()
        .ok_or_else(|| LapsError(format!("no such driver: {driver}")))?;
    let best = own.iter().position(|lap| lap.ms == best_ms).unwrap_or(0);
    let mut lines = vec![format!(
        "{driver}: {} laps, best {} on lap {}",
        own.len(),
        clock(best_ms),
        own[best].number
    )];
    for (index, lap) in own.iter().enumerate() {
        let delta = if index == best {
            "best".to_string()
        } else {
            gap(lap.ms - best_ms)
        };
        let mut line = format!("{:>3} {} {}", lap.number, clock(lap.ms), delta);
        if let Some(tyre) = lap.tyre {
            line.push(' ');
            line.push(tyre.letter());
        }
        lines.push(line);
    }
    Ok(lines.join("\n"))
}

/// One line per driver and tyre: driver, tyre, laps, best lap and mean lap.
pub fn tyres(results: &[TyreStats]) -> String {
    results
        .iter()
        .map(|r| {
            format!(
                "{} {} {} {} {}",
                r.driver,
                r.tyre.letter(),
                r.laps,
                clock(r.best_ms),
                clock(r.mean_ms)
            )
        })
        .collect::<Vec<String>>()
        .join("\n")
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn driver(name: &str, best_ms: u32) -> DriverStats {
        DriverStats {
            driver: name.to_string(),
            laps: 1,
            best_ms,
            mean_ms: best_ms,
            median_ms: best_ms,
            tyres: Vec::new(),
        }
    }

    #[test]
    fn gap_is_measured_from_the_leader_not_the_row_above() {
        // The third driver is 675 ms behind the leader, not 200 ms behind the second.
        let results = [driver("A", 71425), driver("B", 71900), driver("C", 72100)];
        assert_eq!(
            table(&results),
            [
                "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
                "  1 A               1 1:11.425 1:11.425 1:11.425        -",
                "  2 B               1 1:11.900 1:11.900 1:11.900   +0.475",
                "  3 C               1 1:12.100 1:12.100 1:12.100   +0.675",
            ]
            .join("\n")
        );
    }

    #[test]
    fn times_under_ten_seconds_keep_their_leading_zero() {
        let results = [driver("D", 65123)];
        assert_eq!(
            table(&results),
            [
                "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
                "  1 D               1 1:05.123 1:05.123 1:05.123        -",
            ]
            .join("\n")
        );
        assert_eq!(
            driver_report(
                &[Lap {
                    driver: "D".to_string(),
                    number: 1,
                    ms: 65123,
                    tyre: None,
                }],
                "D"
            )
            .unwrap(),
            "D: 1 laps, best 1:05.123 on lap 1\n  1 1:05.123 best"
        );
    }
}
