//! The text printed by the `summary` and `month` commands.

use crate::amount;
use crate::ledger::Entry;
use crate::limits::Limit;
use std::collections::BTreeMap;

/// Width of the category name column in `month` output.
const NAME_WIDTH: usize = 20;
/// Width of the amount column in `month` output.
const AMOUNT_WIDTH: usize = 10;

/// Builds the `summary` report: entry count, income, spending and balance.
/// Spending is shown as a positive amount; the balance is income minus spending.
pub fn summary(entries: &[Entry]) -> String {
    let income: i64 = entries
        .iter()
        .filter(|e| e.cents > 0)
        .map(|e| e.cents)
        .sum();
    let spending: i64 = entries
        .iter()
        .filter(|e| e.cents < 0)
        .map(|e| -e.cents)
        .sum();
    let balance = income - spending;

    format!(
        "entries {}\nincome {}\nspending {}\nbalance {}\n",
        entries.len(),
        amount::format(income),
        amount::format(spending),
        amount::format(balance),
    )
}

/// Builds the `month` report for one year and month.
///
/// One line per category with entries in that month, lowest total first and
/// equal totals by name, then a `TOTAL` line. A month without entries gives
/// only the `TOTAL` line.
pub fn month(entries: &[Entry], year: u32, month: u32) -> String {
    let mut totals: BTreeMap<&str, i64> = BTreeMap::new();
    let mut total = 0;
    for entry in entries
        .iter()
        .filter(|e| e.date.year == year && e.date.month == month)
    {
        *totals.entry(entry.category.as_str()).or_insert(0) += entry.cents;
        total += entry.cents;
    }

    let mut rows: Vec<(&str, i64)> = totals.into_iter().collect();
    rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(b.0)));

    let mut out = String::new();
    for (name, cents) in rows {
        out.push_str(&row(name, cents));
    }
    out.push_str(&row("TOTAL", total));
    out
}

fn row(name: &str, cents: i64) -> String {
    format!(
        "{name:<NAME_WIDTH$} {:>AMOUNT_WIDTH$}\n",
        amount::format(cents)
    )
}

/// A category whose spending in the month is over its limit.
struct Over<'a> {
    category: &'a str,
    spent: i64,
    limit: i64,
}

impl Over<'_> {
    fn excess(&self) -> i64 {
        self.spent - self.limit
    }
}

/// Builds the `check` report.
///
/// One line for each category whose spending in the month is over its limit,
/// largest excess first and equal excesses by name. If none is over, the report
/// is `within limits`. Spending is the sum of the month's negative amounts in
/// the category, without the sign. Categories without a limit are not checked.
pub fn check(entries: &[Entry], limits: &[Limit], year: u32, month: u32) -> String {
    let mut over: Vec<Over> = Vec::new();
    for limit in limits {
        let spent: i64 = entries
            .iter()
            .filter(|e| {
                e.date.year == year
                    && e.date.month == month
                    && e.cents < 0
                    && e.category == limit.category
            })
            .map(|e| -e.cents)
            .sum();
        if spent > limit.cents {
            over.push(Over {
                category: &limit.category,
                spent,
                limit: limit.cents,
            });
        }
    }

    if over.is_empty() {
        return "within limits\n".to_string();
    }
    over.sort_by(|a, b| b.excess().cmp(&a.excess()).then(a.category.cmp(b.category)));

    over.iter()
        .map(|o| {
            format!(
                "{} over by {} (spent {} of {})\n",
                o.category,
                amount::format(o.excess()),
                amount::format(o.spent),
                amount::format(o.limit),
            )
        })
        .collect()
}
