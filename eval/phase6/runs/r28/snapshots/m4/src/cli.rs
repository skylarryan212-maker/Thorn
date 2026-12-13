use std::fs;
use std::path::Path;

use crate::model::{Lap, LapsError, Result};
use crate::parse::{parse_laps, parse_number};
use crate::report::{driver_report, summary, table, tyres};
use crate::stats::{standings, tyre_results};

pub const USAGE: &str = "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE";

/// Runs one command and returns its output.
pub fn run(args: &[String]) -> Result<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.split_first() {
        Some((&"summary", rest)) => {
            let (min_laps, path) = filter_args(rest)?;
            Ok(summary(
                &file_name(path),
                &standings(&load(path)?, min_laps),
            ))
        }
        Some((&"table", rest)) => {
            let (min_laps, path) = filter_args(rest)?;
            Ok(table(&standings(&load(path)?, min_laps)))
        }
        // `car` is the old name of `driver` and still works.
        Some((&("driver" | "car"), [path, driver])) if !is_flag(path) => {
            driver_report(&load(path)?, driver)
        }
        Some((&"tyres", [path])) if !is_flag(path) => Ok(tyres(&tyre_results(&load(path)?))),
        _ => Err(usage()),
    }
}

/// Reads the arguments after `summary` or `table`: an optional `--min-laps N`,
/// then the file. Without the option every driver is included (at least one lap).
fn filter_args<'a>(args: &[&'a str]) -> Result<(usize, &'a str)> {
    match args {
        [path] if !is_flag(path) => Ok((1, *path)),
        ["--min-laps", count, path] if !is_flag(path) => Ok((min_laps(count)?, *path)),
        _ => Err(usage()),
    }
}

/// `N` must be a whole number from 1, written with 1 to 9 digits.
fn min_laps(text: &str) -> Result<usize> {
    parse_number(text)
        .filter(|&n| n >= 1)
        .map(|n| n as usize)
        .ok_or_else(usage)
}

fn is_flag(arg: &str) -> bool {
    arg.starts_with("--")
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
