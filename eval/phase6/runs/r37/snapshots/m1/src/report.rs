//! Reports over parsed entries.

use crate::entry::Entry;
use std::collections::BTreeMap;

/// Formats cents as an amount: at least one digit before the point, two after, `-` if negative.
pub fn format_amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{}{}.{:02}", sign, abs / 100, abs % 100)
}

/// The `summary` report.
pub fn summary(entries: &[Entry]) -> String {
    let income: i64 = entries.iter().filter(|e| e.cents > 0).map(|e| e.cents).sum();
    let spending: i64 = entries.iter().filter(|e| e.cents < 0).map(|e| -e.cents).sum();
    format!(
        "entries {}\nincome {}\nspending {}\nbalance {}\n",
        entries.len(),
        format_amount(income),
        format_amount(spending),
        format_amount(income - spending)
    )
}

/// The `month` report for the given year and month.
pub fn month(entries: &[Entry], year: u32, month: u32) -> String {
    let mut totals: BTreeMap<&str, i64> = BTreeMap::new();
    let mut total = 0;
    for e in entries
        .iter()
        .filter(|e| e.date.year == year && e.date.month == month)
    {
        *totals.entry(e.category.as_str()).or_insert(0) += e.cents;
        total += e.cents;
    }
    let mut rows: Vec<(&str, i64)> = totals.into_iter().collect();
    rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(b.0)));
    let mut out = String::new();
    for (name, cents) in rows {
        out.push_str(&format!("{:<20} {:>10}\n", name, format_amount(cents)));
    }
    out.push_str(&format!("{:<20} {:>10}\n", "TOTAL", format_amount(total)));
    out
}
