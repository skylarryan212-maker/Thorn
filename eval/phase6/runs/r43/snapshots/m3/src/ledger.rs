//! Reading budget files.
//!
//! Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note.
//! Blank lines, lines of spaces and lines whose first field starts with `#`
//! are ignored.

use crate::amount;
use crate::error::ParseError;

/// A calendar date. Dates compare from the year down to the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: u32,
    pub month: u32,
    pub day: u32,
}

/// One budget entry. `cents` is negative for spending and positive for income.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub date: Date,
    pub cents: i64,
    pub category: String,
}

/// Parses a whole budget file.
///
/// Returns the entries in file order, or the first bad line. Each file is
/// checked for date order on its own.
pub fn parse(text: &str) -> Result<Vec<Entry>, ParseError> {
    let mut entries: Vec<Entry> = Vec::new();

    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let fields: Vec<&str> = line.split(' ').filter(|field| !field.is_empty()).collect();
        if fields.is_empty() || fields[0].starts_with('#') {
            continue;
        }

        let fail = |problem: &'static str| ParseError {
            line: number,
            problem,
        };
        if fields.len() < 3 {
            return Err(fail("expected DATE AMOUNT CATEGORY"));
        }
        let date = parse_date(fields[0]).ok_or_else(|| fail("bad date"))?;
        let cents = amount::parse(fields[1]).ok_or_else(|| fail("bad amount"))?;
        let category = fields[2];
        if !is_category(category) {
            return Err(fail("bad category"));
        }
        if entries.last().is_some_and(|previous| date < previous.date) {
            return Err(fail("out of date order"));
        }

        entries.push(Entry {
            date,
            cents,
            category: category.to_string(),
        });
    }

    Ok(entries)
}

/// Parses `YYYY-MM-DD`: a real date whose year is from 2000 to 2099.
pub fn parse_date(field: &str) -> Option<Date> {
    let bytes = field.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year = number(&bytes[0..4])?;
    let month = number(&bytes[5..7])?;
    let day = number(&bytes[8..10])?;

    if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    Some(Date { year, month, day })
}

/// Parses a `YYYY-MM` month argument into `(year, month)`. The year is from
/// 2000 to 2099 and the month from 01 to 12.
pub fn parse_month(field: &str) -> Option<(u32, u32)> {
    let bytes = field.as_bytes();
    if bytes.len() != 7 || bytes[4] != b'-' {
        return None;
    }
    let year = number(&bytes[0..4])?;
    let month = number(&bytes[5..7])?;
    if (2000..=2099).contains(&year) && (1..=12).contains(&month) {
        Some((year, month))
    } else {
        None
    }
}

/// A category is 1 to 20 characters, each a lowercase ASCII letter, a digit or `-`.
pub fn is_category(field: &str) -> bool {
    (1..=20).contains(&field.len())
        && field
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Reads a run of ASCII digits as a number. Empty input or any other byte gives `None`.
fn number(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(bytes.iter().fold(0, |n, &b| n * 10 + u32::from(b - b'0')))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}
