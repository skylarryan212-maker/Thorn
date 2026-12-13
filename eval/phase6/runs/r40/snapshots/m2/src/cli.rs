//! Command-line handling: picks the report, reads the files and returns the output.

use crate::limits::{self, Limit};
use crate::parse::{self, Entry};
use crate::report;
use std::fs;

const USAGE: &str =
    "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM";

/// Runs the program for the given arguments (without the program name).
///
/// Returns the text for stdout, or the message for stderr when the run fails.
/// Usage problems are checked before any file is read. Files are read and
/// checked in the order they are named, and the first error is reported.
pub fn run(args: &[&str]) -> Result<String, String> {
    match args {
        ["summary", file] => Ok(report::summary(&load(file)?)),
        ["month", file, year_month] => {
            let (year, month) = parse::parse_year_month(year_month).ok_or(USAGE)?;
            Ok(report::month(&load(file)?, year, month))
        }
        ["check", file, limits_file, year_month] => {
            let (year, month) = parse::parse_year_month(year_month).ok_or(USAGE)?;
            let entries = load(file)?;
            let limits = load_limits(limits_file)?;
            Ok(report::check(&entries, &limits, year, month))
        }
        _ => Err(USAGE.to_string()),
    }
}

/// Reads a file as text. Bytes that are not UTF-8 are replaced, so they only
/// cause errors where they appear in a checked field.
fn read_text(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|_| format!("cannot read {path}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Reads and parses a budget file.
fn load(path: &str) -> Result<Vec<Entry>, String> {
    let text = read_text(path)?;
    parse::parse(&text).map_err(|e| e.to_string())
}

/// Reads and parses a limits file.
fn load_limits(path: &str) -> Result<Vec<Limit>, String> {
    let text = read_text(path)?;
    limits::parse_limits(&text).map_err(|e| e.to_string())
}
