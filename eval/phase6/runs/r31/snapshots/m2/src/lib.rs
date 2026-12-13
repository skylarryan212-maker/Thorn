//! Parsing and reporting for budget files.

pub mod entry;
pub mod limits;
pub mod report;

pub use entry::{parse_budget, Entry};
pub use limits::{check_report, parse_limits};
pub use report::{format_cents, month_report, summary_report};

pub const USAGE: &str = "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM";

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
pub fn run<F>(args: &[String], read: F) -> Result<String, String>
where
    F: Fn(&str) -> Option<String>,
{
    let load = |file: &str| -> Result<Vec<Entry>, String> {
        let text = read(file).ok_or_else(|| format!("cannot read {file}"))?;
        parse_budget(&text)
    };
    match args {
        [cmd, file] if cmd == "summary" => Ok(summary_report(&load(file)?)),
        [cmd, file, month] if cmd == "month" && valid_month(month) => {
            Ok(month_report(&load(file)?, month))
        }
        [cmd, file, limits, month] if cmd == "check" && valid_month(month) => {
            let entries = load(file)?;
            let text = read(limits).ok_or_else(|| format!("cannot read {limits}"))?;
            Ok(check_report(&entries, &parse_limits(&text)?, month))
        }
        _ => Err(USAGE.to_string()),
    }
}
