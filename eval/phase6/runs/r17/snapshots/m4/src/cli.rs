use std::fs;
use std::path::Path;

use crate::model::{Lap, LapsError, Result};
use crate::parse::parse_laps;
use crate::report::{driver_report, summary, table, tyres};
use crate::stats::{standings, tyre_stats};

pub const USAGE: &str =
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE";

/// Runs one command and returns its output.
pub fn run(args: &[String]) -> Result<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["summary", rest @ ..] => {
            let (min_laps, path) = list_args(rest)?;
            Ok(summary(
                &file_name(path),
                &standings(&load(path)?, min_laps),
            ))
        }
        ["table", rest @ ..] => {
            let (min_laps, path) = list_args(rest)?;
            Ok(table(&standings(&load(path)?, min_laps)))
        }
        ["driver" | "car", path, driver] => driver_report(&load(path)?, driver),
        ["tyres", path] => Ok(tyres(&tyre_stats(&load(path)?))),
        _ => Err(usage()),
    }
}

/// Parses `[--min-laps N] FILE` into the minimum lap count and the file.
fn list_args<'a>(args: &[&'a str]) -> Result<(usize, &'a str)> {
    match args {
        [path] => Ok((1, path)),
        ["--min-laps", n, path] => {
            let valid = (1..=9).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
            match n.parse::<usize>() {
                Ok(min) if valid && min >= 1 => Ok((min, path)),
                _ => Err(usage()),
            }
        }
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
