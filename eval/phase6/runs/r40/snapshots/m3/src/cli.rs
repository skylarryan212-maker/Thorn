//! Command-line handling: picks the report, reads the files and returns the output.

use crate::limits::{self, Limit};
use crate::parse::{self, Entry};
use crate::report;
use std::fs;

const USAGE: &str = "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

/// Runs the program for the given arguments (without the program name).
///
/// Returns the text for stdout, or the message for stderr when the run fails.
/// Usage problems are checked before any file is read. Files are read and
/// checked in the order they are named on the command line, and the first
/// error is reported.
pub fn run(args: &[&str]) -> Result<String, String> {
    match args {
        ["summary", files @ ..] if !files.is_empty() => Ok(report::summary(&load_all(files)?)),
        ["month", year_month, files @ ..] if !files.is_empty() => {
            let (year, month) = parse::parse_year_month(year_month).ok_or(USAGE)?;
            Ok(report::month(&load_all(files)?, year, month))
        }
        ["check", limits_file, year_month, files @ ..] if !files.is_empty() => {
            let (year, month) = parse::parse_year_month(year_month).ok_or(USAGE)?;
            let limits = load_limits(limits_file)?;
            let entries = load_all(files)?;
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

/// Reads and parses one budget file. Its entries must be in date order by
/// themselves. Errors name the file as given.
fn load(path: &str) -> Result<Vec<Entry>, String> {
    let text = read_text(path)?;
    parse::parse(&text).map_err(|e| format!("{path} {e}"))
}

/// Reads and parses every budget file, in the order given, and joins their
/// entries. The files may interleave in date.
fn load_all(paths: &[&str]) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for path in paths {
        entries.extend(load(path)?);
    }
    Ok(entries)
}

/// Reads and parses a limits file. Errors name the file as given.
fn load_limits(path: &str) -> Result<Vec<Limit>, String> {
    let text = read_text(path)?;
    limits::parse_limits(&text).map_err(|e| format!("{path} {e}"))
}
