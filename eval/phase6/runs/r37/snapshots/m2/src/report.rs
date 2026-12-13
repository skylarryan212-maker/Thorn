//! Reports over parsed entries.

use crate::entry::Entry;
use crate::limits::Limit;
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

/// The `check` report: categories whose spending in the month is over their limit.
pub fn check(entries: &[Entry], limits: &[Limit], year: u32, month: u32) -> String {
    let mut spent: BTreeMap<&str, i64> = BTreeMap::new();
    for e in entries
        .iter()
        .filter(|e| e.date.year == year && e.date.month == month && e.cents < 0)
    {
        *spent.entry(e.category.as_str()).or_insert(0) -= e.cents;
    }
    let mut over: Vec<(&str, i64, i64)> = Vec::new();
    for l in limits {
        let s = spent.get(l.category.as_str()).copied().unwrap_or(0);
        if s > l.cents {
            over.push((l.category.as_str(), s, l.cents));
        }
    }
    if over.is_empty() {
        return "within limits\n".to_string();
    }
    over.sort_by(|a, b| (b.1 - b.2).cmp(&(a.1 - a.2)).then(a.0.cmp(b.0)));
    let mut out = String::new();
    for (name, s, l) in over {
        out.push_str(&format!(
            "{} over by {} (spent {} of {})\n",
            name,
            format_amount(s - l),
            format_amount(s),
            format_amount(l)
        ));
    }
    out
}
