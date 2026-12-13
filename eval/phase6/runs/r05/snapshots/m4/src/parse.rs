use std::collections::HashMap;

use crate::model::{Lap, LapsError, Result, Tyre};

pub const HEADER: &str = "driver,lap,ms";
pub const TYRE_HEADER: &str = "driver,lap,ms,tyre";
/// The older spelling of the headers, still accepted.
const LEGACY_HEADER: &str = "car,lap,ms";
const LEGACY_TYRE_HEADER: &str = "car,lap,ms,tyre";
const MAX_MS: u32 = 86_400_000;

/// Parses and validates the contents of a lap file.
pub fn parse_laps(text: &str) -> Result<Vec<Lap>> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let tyres = match lines.first() {
        Some(&HEADER | &LEGACY_HEADER) => false,
        Some(&TYRE_HEADER | &LEGACY_TYRE_HEADER) => true,
        _ => return Err(error(1, &format!("expected {HEADER}"))),
    };
    let mut laps = Vec::new();
    let mut last_lap: HashMap<String, u32> = HashMap::new();
    for (index, line) in lines.iter().enumerate().skip(1) {
        let number = index + 1;
        let lap = parse_record(line, number, tyres)?;
        if lap.number <= last_lap.get(&lap.driver).copied().unwrap_or(0) {
            return Err(error(number, "lap out of order"));
        }
        last_lap.insert(lap.driver.clone(), lap.number);
        laps.push(lap);
    }
    Ok(laps)
}

fn parse_record(line: &str, number: usize, tyres: bool) -> Result<Lap> {
    let fields: Vec<&str> = line.split(',').collect();
    let expected = if tyres { TYRE_HEADER } else { HEADER };
    if fields.len() != if tyres { 4 } else { 3 } {
        return Err(error(number, &format!("expected {expected}")));
    }
    let (driver, lap, ms) = (fields[0], fields[1], fields[2]);
    if !valid_driver(driver) {
        return Err(error(number, "bad driver"));
    }
    let lap = parse_number(lap).ok_or_else(|| error(number, "bad lap"))?;
    let ms = parse_number(ms).ok_or_else(|| error(number, "bad time"))?;
    let tyre = if tyres {
        Some(Tyre::from_letter(fields[3]).ok_or_else(|| error(number, "bad tyre"))?)
    } else {
        None
    };
    if lap < 1 || !(1..=MAX_MS).contains(&ms) {
        return Err(error(number, "lap or time out of range"));
    }
    Ok(Lap {
        driver: driver.to_string(),
        number: lap,
        ms,
        tyre,
    })
}

fn valid_driver(driver: &str) -> bool {
    (1..=20).contains(&driver.len())
        && driver
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn parse_number(text: &str) -> Option<u32> {
    if (1..=9).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

fn error(line: usize, problem: &str) -> LapsError {
    LapsError(format!("line {line}: {problem}"))
}
