//! Command-line handling.

use crate::{entry, limits, report};
use std::fs;

pub const USAGE: &str =
    "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

/// Runs the program on the arguments (without the program name).
/// Returns the text for stdout, or the error message for stderr.
pub fn run(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match args.as_slice() {
        ["summary", files @ ..] if !files.is_empty() => {
            Ok(report::summary(&load_all(files)?))
        }
        ["month", m, files @ ..] if !files.is_empty() => {
            let (year, month) = entry::parse_month(m).ok_or_else(|| USAGE.to_string())?;
            Ok(report::month(&load_all(files)?, year, month))
        }
        ["check", limits_file, m, files @ ..] if !files.is_empty() => {
            let (year, month) = entry::parse_month(m).ok_or_else(|| USAGE.to_string())?;
            let text = read(limits_file)?;
            let limits = limits::parse(&text).map_err(|e| format!("{limits_file} {e}"))?;
            Ok(report::check(&load_all(files)?, &limits, year, month))
        }
        _ => Err(USAGE.to_string()),
    }
}

/// Reads and checks the files in order, returning the entries of all of them.
fn load_all(files: &[&str]) -> Result<Vec<entry::Entry>, String> {
    let mut all = Vec::new();
    for file in files {
        let text = read(file)?;
        let entries = entry::parse(&text).map_err(|e| format!("{file} {e}"))?;
        all.extend(entries);
    }
    Ok(all)
}

fn read(file: &str) -> Result<String, String> {
    fs::read_to_string(file).map_err(|_| format!("cannot read {file}"))
}
