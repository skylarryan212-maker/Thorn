use budget::ledger::parse;
use budget::limits::{self, Limit};
use budget::report::{check, month, summary};

const FIXTURE: &str = include_str!("../fixtures/budget.txt");
const LIMITS: &str = include_str!("../fixtures/limits.txt");

fn limit(category: &str, cents: i64) -> Limit {
    Limit {
        category: category.to_string(),
        cents,
    }
}

/// One `month` line: name left-aligned in 20 columns, a space, amount right-aligned in 10.
fn row(name: &str, amount: &str) -> String {
    format!("{name:<20} {amount:>10}\n")
}

#[test]
fn summary_of_fixture() {
    let entries = parse(FIXTURE).unwrap();
    assert_eq!(
        summary(&entries),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
}

#[test]
fn summary_of_empty_budget() {
    let entries = parse("# nothing yet\n").unwrap();
    assert_eq!(
        summary(&entries),
        "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n"
    );
}

#[test]
fn summary_balance_can_be_negative() {
    let entries = parse("2026-03-01 -5.00 food\n").unwrap();
    assert_eq!(
        summary(&entries),
        "entries 1\nincome 0.00\nspending 5.00\nbalance -5.00\n"
    );
}

#[test]
fn month_of_fixture_matches_the_spec_layout() {
    let entries = parse(FIXTURE).unwrap();
    assert_eq!(
        month(&entries, 2026, 3),
        "rent                    -950.00\n\
         food                    -254.20\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1272.80\n"
    );
}

#[test]
fn month_lines_are_31_characters_wide() {
    let entries = parse(FIXTURE).unwrap();
    for line in month(&entries, 2026, 3).lines() {
        assert_eq!(line.len(), 31, "{line:?}");
    }
}

#[test]
fn month_with_other_entries_only() {
    let entries = parse(FIXTURE).unwrap();
    assert_eq!(
        month(&entries, 2026, 4),
        "rent                    -950.00\n\
         transport                -12.50\n\
         salary                  2500.00\n\
         TOTAL                   1537.50\n"
    );
}

#[test]
fn month_without_entries_prints_only_total() {
    let entries = parse(FIXTURE).unwrap();
    assert_eq!(
        month(&entries, 2026, 5),
        "TOTAL                      0.00\n"
    );
    assert_eq!(month(&[], 2000, 1), "TOTAL                      0.00\n");
}

#[test]
fn equal_totals_are_sorted_by_name() {
    let entries = parse(
        "2026-03-01 -5.00 zeta\n\
         2026-03-01 -5.00 alpha\n\
         2026-03-01 +10.00 mid\n",
    )
    .unwrap();
    assert_eq!(
        month(&entries, 2026, 3),
        [
            row("alpha", "-5.00"),
            row("zeta", "-5.00"),
            row("mid", "10.00"),
            row("TOTAL", "0.00"),
        ]
        .concat()
    );
}

#[test]
fn lowest_total_comes_first() {
    let entries = parse(
        "2026-03-01 +100.00 pay\n\
         2026-03-01 -30.00 food\n\
         2026-03-02 -40.00 food\n\
         2026-03-03 -0.05 coffee\n",
    )
    .unwrap();
    let text = month(&entries, 2026, 3);
    let names: Vec<&str> = text
        .lines()
        .map(|line| line.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(names, ["food", "coffee", "pay", "TOTAL"]);
    assert_eq!(
        text,
        [
            row("food", "-70.00"),
            row("coffee", "-0.05"),
            row("pay", "100.00"),
            row("TOTAL", "29.95"),
        ]
        .concat()
    );
}

#[test]
fn category_whose_entries_cancel_out_still_appears() {
    let entries = parse("2026-03-01 +5.00 food\n2026-03-02 -5.00 food\n").unwrap();
    assert_eq!(
        month(&entries, 2026, 3),
        [row("food", "0.00"), row("TOTAL", "0.00")].concat()
    );
}

#[test]
fn negative_total_has_a_leading_minus() {
    let entries = parse("2026-03-01 -0.05 coffee\n").unwrap();
    assert_eq!(
        month(&entries, 2026, 3),
        [row("coffee", "-0.05"), row("TOTAL", "-0.05")].concat()
    );
}

#[test]
fn check_of_fixture_reports_only_over_limit_categories() {
    let entries = parse(FIXTURE).unwrap();
    let limits = limits::parse(LIMITS).unwrap();
    // March: food spent 254.20 of 200.00; transport 23.00 of 30.00; rent 950.00
    // of 950.00 is not over; fun has no spending.
    assert_eq!(
        check(&entries, &limits, 2026, 3),
        "food over by 54.20 (spent 254.20 of 200.00)\n"
    );
}

#[test]
fn check_reports_within_limits_when_nothing_is_over() {
    let entries = parse(FIXTURE).unwrap();
    let limits = limits::parse(LIMITS).unwrap();
    // April: rent 950.00 of 950.00 and transport 12.50 of 30.00 are within limits.
    assert_eq!(check(&entries, &limits, 2026, 4), "within limits\n");
    assert_eq!(check(&entries, &[], 2026, 3), "within limits\n");
    assert_eq!(check(&[], &limits, 2026, 3), "within limits\n");
}

#[test]
fn check_sorts_by_largest_excess_then_name() {
    let entries = parse(
        "2026-03-01 -30.00 alpha\n\
         2026-03-01 -30.00 zeta\n\
         2026-03-01 -50.00 mid\n\
         2026-03-01 -20.00 low\n",
    )
    .unwrap();
    let limits = vec![
        limit("alpha", 2_000),
        limit("zeta", 2_000),
        limit("mid", 3_000),
        limit("low", 1_000),
    ];
    // Excesses: mid 2000, alpha 1000, zeta 1000, low 1000.
    assert_eq!(
        check(&entries, &limits, 2026, 3),
        "mid over by 20.00 (spent 50.00 of 30.00)\n\
         alpha over by 10.00 (spent 30.00 of 20.00)\n\
         low over by 10.00 (spent 20.00 of 10.00)\n\
         zeta over by 10.00 (spent 30.00 of 20.00)\n"
    );
}

#[test]
fn check_sums_spending_and_ignores_income() {
    let entries = parse(
        "2026-03-01 -30.00 food\n\
         2026-03-02 +100.00 food\n\
         2026-03-03 -25.00 food\n",
    )
    .unwrap();
    // Spent 55.00 (income of 100.00 does not offset it) against 50.00.
    assert_eq!(
        check(&entries, &[limit("food", 5_000)], 2026, 3),
        "food over by 5.00 (spent 55.00 of 50.00)\n"
    );
    // Income alone is never spending.
    let income_only = parse("2026-03-01 +100.00 food\n").unwrap();
    assert_eq!(
        check(&income_only, &[limit("food", 1)], 2026, 3),
        "within limits\n"
    );
}

#[test]
fn check_spending_exactly_at_the_limit_is_within() {
    let entries = parse("2026-03-01 -50.00 food\n").unwrap();
    assert_eq!(
        check(&entries, &[limit("food", 5_000)], 2026, 3),
        "within limits\n"
    );
}

#[test]
fn check_only_counts_the_requested_month() {
    let entries = parse(
        "2026-02-28 -90.00 food\n\
         2026-03-01 -10.00 food\n\
         2026-04-01 -90.00 food\n",
    )
    .unwrap();
    assert_eq!(
        check(&entries, &[limit("food", 1_000)], 2026, 3),
        "within limits\n"
    );
    assert_eq!(
        check(&entries, &[limit("food", 1_000)], 2026, 4),
        "food over by 80.00 (spent 90.00 of 10.00)\n"
    );
}

#[test]
fn check_does_not_check_categories_without_a_limit() {
    let entries = parse("2026-03-01 -500.00 fun\n2026-03-01 -5.00 food\n").unwrap();
    assert_eq!(
        check(&entries, &[limit("food", 500)], 2026, 3),
        "within limits\n"
    );
}
