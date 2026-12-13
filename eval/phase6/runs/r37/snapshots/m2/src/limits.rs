//! Limits files: one `CATEGORY AMOUNT` per line.

use crate::entry::{parse_unsigned_amount, valid_category};
use std::fmt;

/// A monthly spending limit for a category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    pub category: String,
    /// Limit in cents; always positive.
    pub cents: i64,
}

/// A rule broken by a line of a limits file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    WrongFields,
    BadCategory,
    BadAmount,
    DuplicateCategory,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Problem::WrongFields => "expected CATEGORY AMOUNT",
            Problem::BadCategory => "bad category",
            Problem::BadAmount => "bad amount",
            Problem::DuplicateCategory => "duplicate category",
        })
    }
}

/// An error in a limits file: the 1-based line number and the problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub problem: Problem,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "limits line {}: {}", self.line, self.problem)
    }
}

/// Parses the text of a limits file. The first bad line is reported.
pub fn parse(text: &str) -> Result<Vec<Limit>, ParseError> {
    let mut limits: Vec<Limit> = Vec::new();
    for (i, raw) in text.split('\n').enumerate() {
        let line = i + 1;
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let err = |problem| ParseError { line, problem };
        let fields: Vec<&str> = raw.split(' ').filter(|f| !f.is_empty()).collect();
        if fields.is_empty() || fields[0].starts_with('#') {
            continue;
        }
        if fields.len() != 2 {
            return Err(err(Problem::WrongFields));
        }
        if !valid_category(fields[0]) {
            return Err(err(Problem::BadCategory));
        }
        let cents = parse_unsigned_amount(fields[1]).ok_or_else(|| err(Problem::BadAmount))?;
        if limits.iter().any(|l| l.category == fields[0]) {
            return Err(err(Problem::DuplicateCategory));
        }
        limits.push(Limit {
            category: fields[0].to_string(),
            cents,
        });
    }
    Ok(limits)
}
