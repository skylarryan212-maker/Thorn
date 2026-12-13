use std::fs;
use std::path::Path;

use crate::model::{Lap, LapsError, Result};
use crate::parse::parse_laps;
use crate::report::{car_report, summary, table};
use crate::stats::standings;

pub const USAGE: &str = "usage: laps summary FILE | laps table FILE | laps car FILE CAR";

/// Runs one command and returns its output.
pub fn run(args: &[String]) -> Result<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["summary", path] => Ok(summary(&file_name(path), &standings(&load(path)?))),
        ["table", path] => Ok(table(&standings(&load(path)?))),
        ["car", path, car] => car_report(&load(path)?, car),
        _ => Err(LapsError(USAGE.to_string())),
    }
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
