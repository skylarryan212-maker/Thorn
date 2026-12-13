//! Command-line handling: checks the arguments, reads the files, picks the report.

use crate::ledger::{self, Entry};
use crate::limits::{self, Limit};
use crate::report;
use std::fs;

/// The message printed for a bad command line or a bad month argument.
pub const USAGE: &str =
    "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM";

/// Runs one command. `args` are the arguments after the program name.
///
/// On success returns the text for stdout. On failure returns the message for
/// stderr, without the `error: ` prefix.
pub fn run(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["summary", file] => {
            let entries = load(file)?;
            Ok(report::summary(&entries))
        }
        ["month", file, month] => {
            // The month is checked before any file is read.
            let (year, month) = parse_month(month)?;
            let entries = load(file)?;
            Ok(report::month(&entries, year, month))
        }
        ["check", file, limits_file, month] => {
            // The month is checked before any file is read, then the files
            // are read in the order they are named.
            let (year, month) = parse_month(month)?;
            let entries = load(file)?;
            let limits = load_limits(limits_file)?;
            Ok(report::check(&entries, &limits, year, month))
        }
        _ => Err(USAGE.to_string()),
    }
}

fn parse_month(field: &str) -> Result<(u32, u32), String> {
    ledger::parse_month(field).ok_or_else(|| USAGE.to_string())
}

/// Reads a file as text. Bytes that are not UTF-8 are decoded leniently, so
/// they only matter where they appear in a field.
fn read_text(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|_| format!("cannot read {path}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn load(path: &str) -> Result<Vec<Entry>, String> {
    ledger::parse(&read_text(path)?)
}

fn load_limits(path: &str) -> Result<Vec<Limit>, String> {
    limits::parse(&read_text(path)?)
}
