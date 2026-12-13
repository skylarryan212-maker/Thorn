//! The `summary` and `month` reports.

use crate::limits::Limit;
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

/// The `check` report: for each category with a limit whose spending in the
/// month (its negative amounts, without the sign) is over the limit, a line with
/// the excess. The largest excess comes first and equal excesses are ordered by
/// name. If no category is over, the report is `within limits`.
pub fn check(entries: &[Entry], limits: &[Limit], year: u16, month: u8) -> String {
    let mut spent: BTreeMap<&str, i64> = BTreeMap::new();
    for entry in entries
        .iter()
        .filter(|e| e.date.year == year && e.date.month == month && e.cents < 0)
    {
        *spent.entry(entry.category.as_str()).or_insert(0) += -entry.cents;
    }

    // (excess, category, spent, limit) for each category over its limit.
    let mut over: Vec<(i64, &str, i64, i64)> = Vec::new();
    for limit in limits {
        let amount = spent.get(limit.category.as_str()).copied().unwrap_or(0);
        if amount > limit.cents {
            over.push((amount - limit.cents, &limit.category, amount, limit.cents));
        }
    }
    if over.is_empty() {
        return "within limits\n".to_string();
    }
    over.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));

    let mut out = String::new();
    for (excess, name, amount, limit) in over {
        out.push_str(&format!(
            "{name} over by {} (spent {} of {})\n",
            format_amount(excess),
            format_amount(amount),
            format_amount(limit)
        ));
    }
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

    fn limit(category: &str, cents: i64) -> Limit {
        Limit {
            category: category.to_string(),
            cents,
        }
    }

    fn fixture_limits() -> Vec<Limit> {
        vec![
            limit("food", 20_000),
            limit("transport", 3_000),
            limit("rent", 95_000),
            limit("fun", 5_000),
        ]
    }

    #[test]
    fn check_reports_categories_over_their_limit() {
        assert_eq!(
            check(&entries(), &fixture_limits(), 2026, 3),
            "food over by 54.20 (spent 254.20 of 200.00)\n"
        );
    }

    #[test]
    fn check_is_within_limits_when_nothing_is_over() {
        // April: rent is exactly at its limit, transport is under, food and fun have nothing.
        assert_eq!(
            check(&entries(), &fixture_limits(), 2026, 4),
            "within limits\n"
        );
    }

    #[test]
    fn check_with_no_limits_or_no_entries_is_within_limits() {
        assert_eq!(check(&entries(), &[], 2026, 3), "within limits\n");
        assert_eq!(check(&[], &fixture_limits(), 2026, 3), "within limits\n");
    }

    #[test]
    fn check_sorts_by_excess_then_name() {
        let entries = parse(
            "2026-03-01 -10.00 zebra\n\
             2026-03-01 -10.00 apple\n\
             2026-03-01 -30.00 mango\n",
        )
        .unwrap();
        let limits = [
            limit("zebra", 500),
            limit("apple", 500),
            limit("mango", 1_000),
        ];
        assert_eq!(
            check(&entries, &limits, 2026, 3),
            "mango over by 20.00 (spent 30.00 of 10.00)\n\
             apple over by 5.00 (spent 10.00 of 5.00)\n\
             zebra over by 5.00 (spent 10.00 of 5.00)\n"
        );
    }

    #[test]
    fn check_ignores_income_and_other_months() {
        let entries = parse(
            "2026-02-28 -40.00 food\n\
             2026-03-01 +500.00 salary\n\
             2026-03-02 -10.00 food\n\
             2026-04-01 -40.00 food\n",
        )
        .unwrap();
        let limits = [limit("salary", 100), limit("food", 1_000)];
        assert_eq!(check(&entries, &limits, 2026, 3), "within limits\n");
        let limits = [limit("food", 500)];
        assert_eq!(
            check(&entries, &limits, 2026, 3),
            "food over by 5.00 (spent 10.00 of 5.00)\n"
        );
    }

    #[test]
    fn check_limit_with_no_spending_is_not_over() {
        assert_eq!(
            check(&entries(), &[limit("fun", 1)], 2026, 3),
            "within limits\n"
        );
    }
}
