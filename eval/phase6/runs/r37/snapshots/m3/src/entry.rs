//! Budget entries and the parser for budget files.

use std::fmt;

/// A calendar date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: u32,
    pub month: u32,
    pub day: u32,
}

/// One line of a budget file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub date: Date,
    /// Amount in cents; negative is spending, positive is income.
    pub cents: i64,
    pub category: String,
}

/// A rule broken by a line of a budget file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    MissingFields,
    BadDate,
    BadAmount,
    BadCategory,
    OutOfOrder,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Problem::MissingFields => "expected DATE AMOUNT CATEGORY",
            Problem::BadDate => "bad date",
            Problem::BadAmount => "bad amount",
            Problem::BadCategory => "bad category",
            Problem::OutOfOrder => "out of date order",
        })
    }
}

/// An error in a budget file: the 1-based line number and the problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub problem: Problem,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.problem)
    }
}

fn is_leap(year: u32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
    }
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Parses `YYYY-MM` with a year from 2000 to 2099 and a month from 01 to 12.
pub fn parse_month(s: &str) -> Option<(u32, u32)> {
    if s.len() != 7 || s.as_bytes()[4] != b'-' {
        return None;
    }
    let (y, m) = (&s[0..4], &s[5..7]);
    if !all_digits(y) || !all_digits(m) {
        return None;
    }
    let (year, month): (u32, u32) = (y.parse().ok()?, m.parse().ok()?);
    if (2000..=2099).contains(&year) && (1..=12).contains(&month) {
        Some((year, month))
    } else {
        None
    }
}

/// Parses `YYYY-MM-DD`: an existing date with a year from 2000 to 2099.
pub fn parse_date(s: &str) -> Option<Date> {
    if s.len() != 10 || s.as_bytes()[7] != b'-' || !s.is_ascii() {
        return None;
    }
    let (year, month) = parse_month(&s[0..7])?;
    let d = &s[8..10];
    if !all_digits(d) {
        return None;
    }
    let day: u32 = d.parse().ok()?;
    if day >= 1 && day <= days_in_month(year, month) {
        Some(Date { year, month, day })
    } else {
        None
    }
}

/// Parses an amount into cents: optional sign, 1 to 7 digits, a point, two digits; not zero.
pub fn parse_amount(s: &str) -> Option<i64> {
    let (negative, rest) = match s.as_bytes().first()? {
        b'+' => (false, &s[1..]),
        b'-' => (true, &s[1..]),
        _ => (false, s),
    };
    let (whole, frac) = rest.split_once('.')?;
    if !all_digits(whole) || whole.len() > 7 || frac.len() != 2 || !all_digits(frac) {
        return None;
    }
    let cents = whole.parse::<i64>().ok()? * 100 + frac.parse::<i64>().ok()?;
    if cents == 0 {
        return None;
    }
    Some(if negative { -cents } else { cents })
}

/// Parses an unsigned amount (no `+` or `-`) into cents, with the same rules as `parse_amount`.
pub fn parse_unsigned_amount(s: &str) -> Option<i64> {
    if s.starts_with('+') || s.starts_with('-') {
        return None;
    }
    parse_amount(s)
}

/// A category is 1 to 20 characters: lowercase letters, digits or `-`.
pub fn valid_category(s: &str) -> bool {
    (1..=20).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Parses the text of a budget file. The first bad line is reported.
pub fn parse(text: &str) -> Result<Vec<Entry>, ParseError> {
    let mut entries: Vec<Entry> = Vec::new();
    for (i, raw) in text.split('\n').enumerate() {
        let line = i + 1;
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let err = |problem| ParseError { line, problem };
        let fields: Vec<&str> = raw.split(' ').filter(|f| !f.is_empty()).collect();
        if fields.is_empty() || fields[0].starts_with('#') {
            continue;
        }
        if fields.len() < 3 {
            return Err(err(Problem::MissingFields));
        }
        let date = parse_date(fields[0]).ok_or_else(|| err(Problem::BadDate))?;
        let cents = parse_amount(fields[1]).ok_or_else(|| err(Problem::BadAmount))?;
        if !valid_category(fields[2]) {
            return Err(err(Problem::BadCategory));
        }
        if let Some(prev) = entries.last() {
            if date < prev.date {
                return Err(err(Problem::OutOfOrder));
            }
        }
        entries.push(Entry {
            date,
            cents,
            category: fields[2].to_string(),
        });
    }
    Ok(entries)
}
