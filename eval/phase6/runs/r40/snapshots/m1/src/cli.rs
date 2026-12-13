//! Command-line handling: picks the report, reads the file and returns the output.

use crate::parse::{self, Entry};
use crate::report;
use std::fs;

const USAGE: &str = "usage: budget summary FILE | budget month FILE YYYY-MM";

/// Runs the program for the given arguments (without the program name).
///
/// Returns the text for stdout, or the message for stderr when the run fails.
/// Usage problems are checked before the file is read.
pub fn run(args: &[&str]) -> Result<String, String> {
    match args {
        ["summary", file] => Ok(report::summary(&load(file)?)),
        ["month", file, year_month] => {
            let (year, month) = parse::parse_year_month(year_month).ok_or(USAGE)?;
            Ok(report::month(&load(file)?, year, month))
        }
        _ => Err(USAGE.to_string()),
    }
}

/// Reads and parses a budget file. Bytes that are not UTF-8 are replaced, so
/// they only cause errors where they appear in a checked field.
fn load(path: &str) -> Result<Vec<Entry>, String> {
    let bytes = fs::read(path).map_err(|_| format!("cannot read {path}"))?;
    let text = String::from_utf8_lossy(&bytes);
    parse::parse(&text).map_err(|e| e.to_string())
}
