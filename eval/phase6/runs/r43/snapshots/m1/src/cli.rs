//! Command-line handling: checks the arguments, reads the file, picks the report.

use crate::ledger::{self, Entry};
use crate::report;
use std::fs;

/// The message printed for a bad command line or a bad month argument.
pub const USAGE: &str = "usage: budget summary FILE | budget month FILE YYYY-MM";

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
            // The month is checked before the file is read.
            let (year, month) = ledger::parse_month(month).ok_or_else(|| USAGE.to_string())?;
            let entries = load(file)?;
            Ok(report::month(&entries, year, month))
        }
        _ => Err(USAGE.to_string()),
    }
}

/// Reads and parses a budget file. Bytes that are not UTF-8 are decoded
/// leniently, so they only matter where they appear in a field.
fn load(path: &str) -> Result<Vec<Entry>, String> {
    let bytes = fs::read(path).map_err(|_| format!("cannot read {path}"))?;
    ledger::parse(&String::from_utf8_lossy(&bytes))
}
