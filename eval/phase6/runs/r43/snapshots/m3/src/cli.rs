//! Command-line handling: checks the arguments, reads the files, picks the report.

use crate::ledger::{self, Entry};
use crate::limits::{self, Limit};
use crate::report;
use std::fs;

/// The message printed for a bad command line or a bad month argument.
pub const USAGE: &str = "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

/// Runs one command. `args` are the arguments after the program name.
///
/// On success returns the text for stdout. On failure returns the message for
/// stderr, without the `error: ` prefix.
pub fn run(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["summary", files @ ..] if !files.is_empty() => {
            let entries = load_all(files)?;
            Ok(report::summary(&entries))
        }
        ["month", month, files @ ..] if !files.is_empty() => {
            // The month is checked before any file is read.
            let (year, month) = parse_month(month)?;
            let entries = load_all(files)?;
            Ok(report::month(&entries, year, month))
        }
        ["check", limits_path, month, files @ ..] if !files.is_empty() => {
            // The month is checked before any file is read. Then the files are
            // read in the order they are named: the limits file, then the budget files.
            let (year, month) = parse_month(month)?;
            let limits = load_limits(limits_path)?;
            let entries = load_all(files)?;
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

/// Reads and checks each budget file in the order named, and joins their entries.
/// Each file must be in date order by itself; files may interleave.
fn load_all(paths: &[&str]) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for path in paths {
        let text = read_text(path)?;
        let parsed = ledger::parse(&text).map_err(|err| format!("{path} {err}"))?;
        entries.extend(parsed);
    }
    Ok(entries)
}

fn load_limits(path: &str) -> Result<Vec<Limit>, String> {
    let text = read_text(path)?;
    limits::parse(&text).map_err(|err| format!("{path} {err}"))
}
