//! The `summary` and `month` reports.

use crate::parse::Entry;
use std::collections::BTreeMap;

/// Formats cents as an amount: at least one digit before the point, exactly
/// two after it, and a `-` when negative. For example `-54.20`, `0.00`, `2500.00`.
pub fn format_amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let magnitude = cents.unsigned_abs();
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}

/// The `summary` report: entry count, total income, total spending as a
/// positive amount, and the balance (income minus spending).
pub fn summary(entries: &[Entry]) -> String {
    let income: i64 = entries
        .iter()
        .filter(|e| e.cents > 0)
        .map(|e| e.cents)
        .sum();
    let spending: i64 = -entries
        .iter()
        .filter(|e| e.cents < 0)
        .map(|e| e.cents)
        .sum::<i64>();
    let balance = income - spending;
    format!(
        "entries {}\nincome {}\nspending {}\nbalance {}\n",
        entries.len(),
        format_amount(income),
        format_amount(spending),
        format_amount(balance)
    )
}

/// The `month` report: the total of each category with entries in the month,
/// lowest total first and equal totals by name, then the month's `TOTAL`.
pub fn month(entries: &[Entry], year: u16, month: u8) -> String {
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

/// One report line: the name left-aligned in 20 columns, a space, and the
/// amount right-aligned in 10 columns.
fn row(name: &str, cents: i64) -> String {
    format!("{:<20} {:>10}\n", name, format_amount(cents))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    const FIXTURE: &str = "\
# March 2026
2026-03-01 +2500.00 salary March pay
2026-03-01 -950.00 rent
2026-03-02 -54.20 food weekly shop
2026-03-09 -61.35 food
2026-03-14 -23.00 transport bus pass
2026-03-16 -138.65 food party

2026-04-01 +2500.00 salary
2026-04-01 -950.00 rent
2026-04-03 -12.50 transport
";

    fn entries() -> Vec<Entry> {
        parse(FIXTURE).unwrap()
    }

    #[test]
    fn amounts_format_with_two_decimals() {
        assert_eq!(format_amount(0), "0.00");
        assert_eq!(format_amount(1), "0.01");
        assert_eq!(format_amount(-5), "-0.05");
        assert_eq!(format_amount(-5420), "-54.20");
        assert_eq!(format_amount(250_000), "2500.00");
        assert_eq!(format_amount(-999_999_999), "-9999999.99");
    }

    #[test]
    fn summary_of_fixture() {
        assert_eq!(
            summary(&entries()),
            "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
        );
    }

    #[test]
    fn summary_of_no_entries() {
        assert_eq!(
            summary(&[]),
            "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n"
        );
    }

    #[test]
    fn summary_balance_can_be_negative() {
        let entries = parse("2026-03-01 -10.00 food\n").unwrap();
        assert_eq!(
            summary(&entries),
            "entries 1\nincome 0.00\nspending 10.00\nbalance -10.00\n"
        );
    }

    #[test]
    fn month_of_fixture() {
        assert_eq!(
            month(&entries(), 2026, 3),
            "rent                    -950.00\n\
             food                    -254.20\n\
             transport                -23.00\n\
             salary                  2500.00\n\
             TOTAL                   1272.80\n"
        );
    }

    #[test]
    fn month_rows_are_31_columns_wide() {
        for line in month(&entries(), 2026, 3).lines() {
            assert_eq!(line.len(), 31, "{line:?}");
        }
    }

    #[test]
    fn month_without_entries_has_only_total() {
        assert_eq!(
            month(&entries(), 2026, 5),
            format!("TOTAL{}0.00\n", " ".repeat(22))
        );
    }

    #[test]
    fn month_only_counts_its_own_entries() {
        assert_eq!(
            month(&entries(), 2026, 4),
            "rent                    -950.00\n\
             transport                -12.50\n\
             salary                  2500.00\n\
             TOTAL                   1537.50\n"
        );
    }

    #[test]
    fn equal_totals_are_ordered_by_name() {
        let entries =
            parse("2026-03-01 -5.00 zebra\n2026-03-01 -5.00 apple\n2026-03-01 -5.00 mango\n")
                .unwrap();
        let out = month(&entries, 2026, 3);
        let names: Vec<&str> = out
            .lines()
            .map(|l| l.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(names, ["apple", "mango", "zebra", "TOTAL"]);
    }

    #[test]
    fn a_category_with_net_zero_is_still_listed() {
        let entries = parse("2026-03-01 -5.00 food\n2026-03-02 +5.00 food\n").unwrap();
        assert_eq!(
            month(&entries, 2026, 3),
            "food                       0.00\nTOTAL                      0.00\n"
        );
    }
}
