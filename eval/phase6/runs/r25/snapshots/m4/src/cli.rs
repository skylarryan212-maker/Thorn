use std::fs;
use std::path::Path;

use crate::model::{Lap, LapsError, Result};
use crate::parse::parse_laps;
use crate::report::{driver_report, summary, table, tyre_report};
use crate::stats::{standings, tyre_standings, with_min_laps};

pub const USAGE: &str = "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE";

/// Runs one command and returns its output.
pub fn run(args: &[String]) -> Result<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["summary", rest @ ..] => {
            let (min_laps, path) = options(rest)?;
            let results = with_min_laps(standings(&load(path)?), min_laps);
            Ok(summary(&file_name(path), &results))
        }
        ["table", rest @ ..] => {
            let (min_laps, path) = options(rest)?;
            Ok(table(&with_min_laps(standings(&load(path)?), min_laps)))
        }
        // `car` is the older name of `driver` and still works.
        ["driver" | "car", path, driver] => driver_report(&load(path)?, driver),
        ["tyres", path] => Ok(tyre_report(&tyre_standings(&load(path)?))),
        _ => Err(usage()),
    }
}

/// Reads the arguments after `summary` or `table`, which are either `FILE` or
/// `--min-laps N FILE`. Returns the minimum number of laps (1 when absent) and the path.
fn options<'a>(args: &[&'a str]) -> Result<(usize, &'a str)> {
    match args {
        [path] if *path != "--min-laps" => Ok((1, *path)),
        ["--min-laps", count, path] => Ok((min_laps(count)?, *path)),
        _ => Err(usage()),
    }
}

/// Parses N, which is written with 1 to 9 digits and must be at least 1.
fn min_laps(text: &str) -> Result<usize> {
    let digits = (1..=9).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    match text.parse::<usize>() {
        Ok(n) if digits && n >= 1 => Ok(n),
        _ => Err(usage()),
    }
}

fn usage() -> LapsError {
    LapsError(USAGE.to_string())
}

fn load(path: &str) -> Result<Vec<Lap>> {
    let text = fs::read_to_string(path).map_err(|_| LapsError(format!("cannot read {path}")))?;
    parse_laps(&text)
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
