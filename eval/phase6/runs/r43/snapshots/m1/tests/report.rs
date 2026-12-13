use budget::ledger::parse;
use budget::report::{month, summary};

const FIXTURE: &str = include_str!("../fixtures/budget.txt");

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
