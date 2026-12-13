//! Reading limits files.
//!
//! Each line is a limit `CATEGORY AMOUNT`. Blank lines, lines of spaces and
//! lines whose first field starts with `#` are ignored, as in budget files.

use crate::amount;
use crate::error::ParseError;
use crate::ledger;

/// A monthly spending limit for one category. `cents` is always positive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    pub category: String,
    pub cents: i64,
}

/// Parses a whole limits file.
///
/// Returns the limits in file order, or the first bad line.
pub fn parse(text: &str) -> Result<Vec<Limit>, ParseError> {
    let mut limits: Vec<Limit> = Vec::new();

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
        if fields.len() != 2 {
            return Err(fail("expected CATEGORY AMOUNT"));
        }
        let category = fields[0];
        if !ledger::is_category(category) {
            return Err(fail("bad category"));
        }
        let cents = parse_limit_amount(fields[1]).ok_or_else(|| fail("bad amount"))?;
        if limits.iter().any(|limit| limit.category == category) {
            return Err(fail("duplicate category"));
        }

        limits.push(Limit {
            category: category.to_string(),
            cents,
        });
    }

    Ok(limits)
}

/// A limit amount is unsigned: the budget-file amount rules, but no `+` or `-`.
fn parse_limit_amount(field: &str) -> Option<i64> {
    if field.starts_with(['+', '-']) {
        return None;
    }
    amount::parse(field)
}
