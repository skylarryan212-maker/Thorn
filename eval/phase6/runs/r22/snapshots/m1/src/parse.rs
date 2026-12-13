use std::collections::HashMap;

use crate::model::{Lap, LapsError, Result};

pub const HEADER: &str = "car,lap,ms";
const MAX_MS: u32 = 86_400_000;

/// Parses and validates the contents of a lap file.
pub fn parse_laps(text: &str) -> Result<Vec<Lap>> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    if lines.first() != Some(&HEADER) {
        return Err(error(1, &format!("expected {HEADER}")));
    }
    let mut laps = Vec::new();
    let mut last_lap: HashMap<String, u32> = HashMap::new();
    for (index, line) in lines.iter().enumerate().skip(1) {
        let number = index + 1;
        let lap = parse_record(line, number)?;
        if lap.number <= last_lap.get(&lap.car).copied().unwrap_or(0) {
            return Err(error(number, "lap out of order"));
        }
        last_lap.insert(lap.car.clone(), lap.number);
        laps.push(lap);
    }
    Ok(laps)
}

fn parse_record(line: &str, number: usize) -> Result<Lap> {
    let fields: Vec<&str> = line.split(',').collect();
    let [car, lap, ms] = fields[..] else {
        return Err(error(number, &format!("expected {HEADER}")));
    };
    if !valid_car(car) {
        return Err(error(number, "bad car"));
    }
    let lap = parse_number(lap).ok_or_else(|| error(number, "bad lap"))?;
    let ms = parse_number(ms).ok_or_else(|| error(number, "bad time"))?;
    if lap < 1 || !(1..=MAX_MS).contains(&ms) {
        return Err(error(number, "lap or time out of range"));
    }
    Ok(Lap {
        car: car.to_string(),
        number: lap,
        ms,
    })
}

fn valid_car(car: &str) -> bool {
    (1..=20).contains(&car.len())
        && car
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Parses a `--min-laps` value: 1 to 9 digits, at least 1.
pub fn parse_min_laps(text: &str) -> Option<usize> {
    parse_number(text).filter(|&n| n >= 1).map(|n| n as usize)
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
