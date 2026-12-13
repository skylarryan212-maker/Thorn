use crate::model::{DriverStats, Lap, LapsError, Result, TyreStats};
use crate::timefmt::{clock, gap};

pub fn summary(file_name: &str, results: &[DriverStats]) -> String {
    let rows: Vec<String> = results
        .iter()
        .map(|r| {
            format!(
                "{{\"driver\":{},\"laps\":{},\"best_ms\":{},\"mean_ms\":{},\"median_ms\":{},\"tyres\":[{}]}}",
                json_string(&r.driver),
                r.laps,
                r.best_ms,
                r.mean_ms,
                r.median_ms,
                r.tyres
                    .iter()
                    .map(|t| format!("\"{}\"", t.letter()))
                    .collect::<Vec<_>>()
                    .join(",")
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
    let leader = results.first();
    for (index, r) in results.iter().enumerate() {
        let delta = if index == 0 {
            "-".to_string()
        } else {
            gap(r.best_ms - leader.map_or(0, |l| l.best_ms))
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

pub fn tyres(results: &[TyreStats]) -> String {
    let lines: Vec<String> = results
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
        .collect();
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
        let tyre = lap
            .tyre
            .map_or(String::new(), |t| format!(" {}", t.letter()));
        lines.push(format!(
            "{:>3} {} {}{}",
            lap.number,
            clock(lap.ms),
            delta,
            tyre
        ));
    }
    Ok(lines.join("\n"))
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
