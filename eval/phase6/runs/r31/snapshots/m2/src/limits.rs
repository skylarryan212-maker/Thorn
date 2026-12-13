//! Spending limits and the `check` report.

use crate::entry::{parse_amount, valid_category, Entry};
use crate::report::format_cents;
use std::collections::BTreeMap;

/// Parses a limits file into category -> limit in cents.
/// The error is `limits line N: PROBLEM` for the first bad line.
pub fn parse_limits(text: &str) -> Result<BTreeMap<String, i64>, String> {
    let mut limits = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let err = |problem: &str| format!("limits line {}: {}", i + 1, problem);
        let fields: Vec<&str> = line.split(' ').filter(|f| !f.is_empty()).collect();
        if fields.is_empty() || fields[0].starts_with('#') {
            continue;
        }
        if fields.len() != 2 {
            return Err(err("expected CATEGORY AMOUNT"));
        }
        if !valid_category(fields[0]) {
            return Err(err("bad category"));
        }
        let unsigned = !fields[1].starts_with(['+', '-']);
        let cents = match parse_amount(fields[1]) {
            Some(c) if unsigned => c,
            _ => return Err(err("bad amount")),
        };
        if limits.insert(fields[0].to_string(), cents).is_some() {
            return Err(err("duplicate category"));
        }
    }
    Ok(limits)
}

/// Lists the categories whose spending in `month` (`YYYY-MM`) is over their limit,
/// the largest excess first and equal excesses by name.
pub fn check_report(entries: &[Entry], limits: &BTreeMap<String, i64>, month: &str) -> String {
    let mut spent: BTreeMap<&str, i64> = BTreeMap::new();
    for e in entries.iter().filter(|e| e.date.starts_with(month) && e.cents < 0) {
        *spent.entry(e.category.as_str()).or_insert(0) -= e.cents;
    }
    let mut over: Vec<(&str, i64, i64)> = spent
        .into_iter()
        .filter_map(|(name, s)| match limits.get(name) {
            Some(&limit) if s > limit => Some((name, s, limit)),
            _ => None,
        })
        .collect();
    over.sort_by(|a, b| (b.1 - b.2).cmp(&(a.1 - a.2)).then(a.0.cmp(b.0)));
    if over.is_empty() {
        return "within limits\n".to_string();
    }
    let mut out = String::new();
    for (name, s, limit) in over {
        out.push_str(&format!(
            "{name} over by {} (spent {} of {})\n",
            format_cents(s - limit),
            format_cents(s),
            format_cents(limit)
        ));
    }
    out
}
