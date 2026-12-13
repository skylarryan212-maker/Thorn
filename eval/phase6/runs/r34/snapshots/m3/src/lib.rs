//! `budget`: reports on a personal budget kept in a text file.

use std::collections::BTreeMap;
use std::fmt;

pub const USAGE: &str =
    "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

/// One valid line of a budget file. The amount is in cents (negative = spending).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// `(year, month, day)`
    pub date: (u32, u32, u32),
    pub cents: i64,
    pub category: String,
}

/// A problem with a line of a budget file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub problem: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for ParseError {}

fn is_leap(y: u32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: u32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(y) {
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
    let b = s.as_bytes();
    if b.len() != 7 || b[4] != b'-' || !all_digits(&s[..4]) || !all_digits(&s[5..]) {
        return None;
    }
    let y: u32 = s[..4].parse().ok()?;
    let m: u32 = s[5..].parse().ok()?;
    if (2000..=2099).contains(&y) && (1..=12).contains(&m) {
        Some((y, m))
    } else {
        None
    }
}

/// Parses `YYYY-MM-DD`, which must be an existing date in 2000..=2099.
pub fn parse_date(s: &str) -> Option<(u32, u32, u32)> {
    // All characters must be ASCII, so slicing by byte index is safe below.
    if s.len() != 10 || !s.is_ascii() || s.as_bytes()[7] != b'-' {
        return None;
    }
    let (y, m) = parse_month(&s[..7])?;
    if !all_digits(&s[8..]) {
        return None;
    }
    let d: u32 = s[8..].parse().ok()?;
    if d >= 1 && d <= days_in_month(y, m) {
        Some((y, m, d))
    } else {
        None
    }
}

/// Parses an amount into cents: optional sign, 1 to 7 digits, a point, two digits, not zero.
pub fn parse_amount(s: &str) -> Option<i64> {
    let (negative, body) = match s.as_bytes().first()? {
        b'+' => (false, &s[1..]),
        b'-' => (true, &s[1..]),
        _ => (false, s),
    };
    let (whole, frac) = body.split_once('.')?;
    if !all_digits(whole) || whole.len() > 7 || frac.len() != 2 || !all_digits(frac) {
        return None;
    }
    let cents = whole.parse::<i64>().ok()? * 100 + frac.parse::<i64>().ok()?;
    if cents == 0 {
        return None;
    }
    Some(if negative { -cents } else { cents })
}

/// A category is 1 to 20 characters, each a lowercase letter, a digit or `-`.
pub fn valid_category(s: &str) -> bool {
    (1..=20).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Parses the whole text of a budget file. The first bad line is reported.
pub fn parse_budget(text: &str) -> Result<Vec<Entry>, ParseError> {
    let mut entries: Vec<Entry> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line_no = i + 1;
        let err = |problem| ParseError { line: line_no, problem };
        let fields: Vec<&str> = line.split(' ').filter(|f| !f.is_empty()).collect();
        match fields.first() {
            None => continue,
            Some(f) if f.starts_with('#') => continue,
            _ => {}
        }
        if fields.len() < 3 {
            return Err(err("expected DATE AMOUNT CATEGORY"));
        }
        let date = parse_date(fields[0]).ok_or_else(|| err("bad date"))?;
        let cents = parse_amount(fields[1]).ok_or_else(|| err("bad amount"))?;
        if !valid_category(fields[2]) {
            return Err(err("bad category"));
        }
        if let Some(prev) = entries.last() {
            if date < prev.date {
                return Err(err("out of date order"));
            }
        }
        entries.push(Entry { date, cents, category: fields[2].to_string() });
    }
    Ok(entries)
}

/// Formats cents with at least one digit before the point, two after, and `-` if negative.
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let a = cents.unsigned_abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// The text printed by `budget summary`.
pub fn summary(entries: &[Entry]) -> String {
    let income: i64 = entries.iter().filter(|e| e.cents > 0).map(|e| e.cents).sum();
    let spending: i64 = -entries.iter().filter(|e| e.cents < 0).map(|e| e.cents).sum::<i64>();
    format!(
        "entries {}\nincome {}\nspending {}\nbalance {}\n",
        entries.len(),
        format_cents(income),
        format_cents(spending),
        format_cents(income - spending)
    )
}

/// The text printed by `budget month`.
pub fn month_report(entries: &[Entry], month: (u32, u32)) -> String {
    let mut totals: BTreeMap<&str, i64> = BTreeMap::new();
    let mut total = 0i64;
    for e in entries.iter().filter(|e| (e.date.0, e.date.1) == month) {
        *totals.entry(e.category.as_str()).or_insert(0) += e.cents;
        total += e.cents;
    }
    let mut rows: Vec<(&str, i64)> = totals.into_iter().collect();
    // BTreeMap order is by name and the sort is stable, so equal totals stay by name.
    rows.sort_by_key(|&(_, t)| t);
    let mut out = String::new();
    for (name, t) in rows {
        out.push_str(&format!("{:<20} {:>10}\n", name, format_cents(t)));
    }
    out.push_str(&format!("{:<20} {:>10}\n", "TOTAL", format_cents(total)));
    out
}

/// A problem with a line of a limits file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitsError {
    pub line: usize,
    pub problem: &'static str,
}

impl fmt::Display for LimitsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for LimitsError {}

/// Parses the text of a limits file (`CATEGORY AMOUNT` per line) into cents per category.
/// The first bad line is reported.
pub fn parse_limits(text: &str) -> Result<BTreeMap<String, i64>, LimitsError> {
    let mut limits = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let err = |problem| LimitsError { line: i + 1, problem };
        let fields: Vec<&str> = line.split(' ').filter(|f| !f.is_empty()).collect();
        match fields.first() {
            None => continue,
            Some(f) if f.starts_with('#') => continue,
            _ => {}
        }
        if fields.len() != 2 {
            return Err(err("expected CATEGORY AMOUNT"));
        }
        if !valid_category(fields[0]) {
            return Err(err("bad category"));
        }
        // The amount has no sign.
        let cents = if fields[1].starts_with(['+', '-']) {
            None
        } else {
            parse_amount(fields[1])
        };
        let cents = cents.ok_or_else(|| err("bad amount"))?;
        if limits.insert(fields[0].to_string(), cents).is_some() {
            return Err(err("duplicate category"));
        }
    }
    Ok(limits)
}

/// The text printed by `budget check`: one line per category whose spending in the month is
/// over its limit, largest excess first and equal excesses by name; or `within limits`.
pub fn check_report(entries: &[Entry], limits: &BTreeMap<String, i64>, month: (u32, u32)) -> String {
    let mut spent: BTreeMap<&str, i64> = BTreeMap::new();
    for e in entries
        .iter()
        .filter(|e| (e.date.0, e.date.1) == month && e.cents < 0)
    {
        *spent.entry(e.category.as_str()).or_insert(0) += -e.cents;
    }
    // (name, excess, spent, limit); BTreeMap order is by name and the sort is stable.
    let mut over: Vec<(&str, i64, i64, i64)> = spent
        .into_iter()
        .filter_map(|(name, s)| {
            let limit = *limits.get(name)?;
            (s > limit).then_some((name, s - limit, s, limit))
        })
        .collect();
    over.sort_by_key(|&(_, excess, _, _)| std::cmp::Reverse(excess));
    if over.is_empty() {
        return "within limits\n".to_string();
    }
    let mut out = String::new();
    for (name, excess, s, limit) in over {
        out.push_str(&format!(
            "{name} over by {} (spent {} of {})\n",
            format_cents(excess),
            format_cents(s),
            format_cents(limit)
        ));
    }
    out
}

fn read_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|_| format!("cannot read {path}"))
}
/// Reads and parses every budget file, in the order given, into one list of entries.
/// Each file must be in date order by itself. Errors name the file as given.
pub fn load_budgets(paths: &[String]) -> Result<Vec<Entry>, String> {
    let mut all = Vec::new();
    for path in paths {
        let entries = parse_budget(&read_file(path)?).map_err(|e| format!("{path} {e}"))?;
        all.extend(entries);
    }
    Ok(all)
}

/// Runs the program on its arguments (without the program name).
/// Returns the stdout text, or the error message.
pub fn run(args: &[String]) -> Result<String, String> {
    let usage = || USAGE.to_string();
    match args {
        [cmd, files @ ..] if cmd == "summary" && !files.is_empty() => {
            Ok(summary(&load_budgets(files)?))
        }
        [cmd, month, files @ ..] if cmd == "month" && !files.is_empty() => {
            let month = parse_month(month).ok_or_else(usage)?;
            Ok(month_report(&load_budgets(files)?, month))
        }
        [cmd, limits, month, files @ ..] if cmd == "check" && !files.is_empty() => {
            let month = parse_month(month).ok_or_else(usage)?;
            let limits =
                parse_limits(&read_file(limits)?).map_err(|e| format!("{limits} {e}"))?;
            Ok(check_report(&load_budgets(files)?, &limits, month))
        }
        _ => Err(usage()),
    }
}
