//! The summary and month reports.

use crate::entry::Entry;
use std::collections::BTreeMap;

/// Formats cents as an amount with at least one digit before the point and two after.
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

pub fn summary_report(entries: &[Entry]) -> String {
    let income: i64 = entries.iter().map(|e| e.cents).filter(|&c| c > 0).sum();
    let spending: i64 = -entries.iter().map(|e| e.cents).filter(|&c| c < 0).sum::<i64>();
    format!(
        "entries {}\nincome {}\nspending {}\nbalance {}\n",
        entries.len(),
        format_cents(income),
        format_cents(spending),
        format_cents(income - spending)
    )
}

/// `month` is `YYYY-MM`.
pub fn month_report(entries: &[Entry], month: &str) -> String {
    let mut totals: BTreeMap<&str, i64> = BTreeMap::new();
    let mut all = 0;
    for e in entries.iter().filter(|e| e.date.starts_with(month)) {
        *totals.entry(e.category.as_str()).or_insert(0) += e.cents;
        all += e.cents;
    }
    let mut rows: Vec<(&str, i64)> = totals.into_iter().collect();
    rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(b.0)));
    let mut out = String::new();
    for (name, total) in rows {
        out.push_str(&format!("{:<20} {:>10}\n", name, format_cents(total)));
    }
    out.push_str(&format!("{:<20} {:>10}\n", "TOTAL", format_cents(all)));
    out
}
