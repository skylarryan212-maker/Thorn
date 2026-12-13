use std::fs;
use std::path::Path;

use crate::model::{Lap, LapsError, Result};
use crate::parse::parse_laps;
use crate::report::{driver_report, summary, table, tyres};
use crate::stats::{standings, tyre_standings};

pub const USAGE: &str =
    "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE";

/// Runs one command and returns its output.
pub fn run(args: &[String]) -> Result<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["summary", rest @ ..] => {
            let (min_laps, path) = list_options(rest)?;
            Ok(summary(
                &file_name(path),
                &standings(&load(path)?, min_laps),
            ))
        }
        ["table", rest @ ..] => {
            let (min_laps, path) = list_options(rest)?;
            Ok(table(&standings(&load(path)?, min_laps)))
        }
        ["tyres", path] => Ok(tyres(&tyre_standings(&load(path)?))),
        ["driver" | "car", path, driver] => driver_report(&load(path)?, driver),
        _ => Err(usage()),
    }
}

fn usage() -> LapsError {
    LapsError(USAGE.to_string())
}

/// Reads `[--min-laps N] FILE`, returning the minimum number of laps and the file.
fn list_options<'a>(args: &[&'a str]) -> Result<(usize, &'a str)> {
    match args {
        [path] => Ok((1, path)),
        ["--min-laps", n, path] => Ok((parse_min_laps(n)?, path)),
        _ => Err(usage()),
    }
}

fn parse_min_laps(text: &str) -> Result<usize> {
    if (1..=9).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()) {
        match text.parse::<usize>() {
            Ok(n) if n >= 1 => return Ok(n),
            _ => {}
        }
    }
    Err(usage())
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
