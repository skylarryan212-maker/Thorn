//! Command-line handling.

use crate::{entry, limits, report};
use std::fs;

pub const USAGE: &str = "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM";

/// Runs the program on the arguments (without the program name).
/// Returns the text for stdout, or the error message for stderr.
pub fn run(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match args.as_slice() {
        ["summary", file] => Ok(report::summary(&load(file)?)),
        ["month", file, m] => {
            let (year, month) = entry::parse_month(m).ok_or_else(|| USAGE.to_string())?;
            Ok(report::month(&load(file)?, year, month))
        }
        ["check", file, limits_file, m] => {
            let (year, month) = entry::parse_month(m).ok_or_else(|| USAGE.to_string())?;
            let entries = load(file)?;
            let text = read(limits_file)?;
            let limits = limits::parse(&text).map_err(|e| e.to_string())?;
            Ok(report::check(&entries, &limits, year, month))
        }
        _ => Err(USAGE.to_string()),
    }
}

fn load(file: &str) -> Result<Vec<entry::Entry>, String> {
    let text = read(file)?;
    entry::parse(&text).map_err(|e| e.to_string())
}

fn read(file: &str) -> Result<String, String> {
    fs::read_to_string(file).map_err(|_| format!("cannot read {file}"))
}
