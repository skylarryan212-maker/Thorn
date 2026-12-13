//! Parsing and reporting for budget files.

pub mod entry;
pub mod limits;
pub mod report;

pub use entry::{parse_budget, Entry};
pub use limits::{check_report, parse_limits};
pub use report::{format_cents, month_report, summary_report};

pub const USAGE: &str =
    "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

/// Returns true if `s` is a month of the form `YYYY-MM`, year 2000-2099, month 01-12.
pub fn valid_month(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 7 || b[4] != b'-' {
        return false;
    }
    if !b[..4].iter().chain(b[5..].iter()).all(u8::is_ascii_digit) {
        return false;
    }
    let year: u32 = s[..4].parse().unwrap();
    let month: u32 = s[5..].parse().unwrap();
    (2000..=2099).contains(&year) && (1..=12).contains(&month)
}

/// Runs the program on the arguments (without the program name).
/// `read` loads a file's text. Returns the text for stdout, or the error message.
/// Files are read and checked in the order they are named; errors name the file as given.
pub fn run<F>(args: &[String], read: F) -> Result<String, String>
where
    F: Fn(&str) -> Option<String>,
{
    let text_of = |path: &str| read(path).ok_or_else(|| format!("cannot read {path}"));
    let load_all = |paths: &[String]| -> Result<Vec<Entry>, String> {
        let mut all = Vec::new();
        for path in paths {
            let entries = parse_budget(&text_of(path)?).map_err(|e| format!("{path} {e}"))?;
            all.extend(entries);
        }
        Ok(all)
    };
    match args {
        [cmd, files @ ..] if cmd == "summary" && !files.is_empty() => {
            Ok(summary_report(&load_all(files)?))
        }
        [cmd, month, files @ ..] if cmd == "month" && valid_month(month) && !files.is_empty() => {
            Ok(month_report(&load_all(files)?, month))
        }
        [cmd, limits, month, files @ ..]
            if cmd == "check" && valid_month(month) && !files.is_empty() =>
        {
            let limit_map = parse_limits(&text_of(limits)?).map_err(|e| format!("{limits} {e}"))?;
            Ok(check_report(&load_all(files)?, &limit_map, month))
        }
        _ => Err(USAGE.to_string()),
    }
}
