use budget::entry::{parse, parse_amount, parse_date, parse_month, Problem};
use budget::report::{format_amount, month, summary};
use std::process::Command;

fn err(text: &str) -> String {
    parse(text).unwrap_err().to_string()
}

#[test]
fn parses_entries_and_ignores_blank_and_comments() {
    let e = parse("# c\n\n   \n  # x\n2026-03-01 +2500.00 salary March pay\n2026-03-01   -5.05   a-1\n").unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!(e[0].cents, 250000);
    assert_eq!(e[1].cents, -505);
    assert_eq!(e[1].category, "a-1");
}

#[test]
fn line_errors() {
    assert_eq!(err("2026-03-01 -1.00"), "line 1: expected DATE AMOUNT CATEGORY");
    assert_eq!(err("\n# x\nfoo"), "line 3: expected DATE AMOUNT CATEGORY");
    assert_eq!(err("2026-02-29 -1.00 a"), "line 1: bad date");
    assert_eq!(err("2026-03-01 1.0 a"), "line 1: bad amount");
    assert_eq!(err("2026-03-01 -1.00 Food"), "line 1: bad category");
    assert_eq!(
        err("2026-03-02 -1.00 a\n2026-03-01 -1.00 a"),
        "line 2: out of date order"
    );
    // checking order: date before amount before category before order
    assert_eq!(err("x y Z"), "line 1: bad date");
    assert_eq!(err("2026-03-01 x Z"), "line 1: bad amount");
    // first bad line wins
    assert_eq!(err("2026-03-01 -1.00 a\nbad 1 1\n2026-03-01 x a"), "line 2: bad date");
    assert_eq!(parse("2026-03-01 -1.00").unwrap_err().problem, Problem::MissingFields);
}

#[test]
fn dates() {
    assert!(parse_date("2024-02-29").is_some());
    assert!(parse_date("2000-02-29").is_some());
    assert!(parse_date("2100-01-01").is_none());
    assert!(parse_date("1999-12-31").is_none());
    assert!(parse_date("2099-12-31").is_some());
    assert!(parse_date("2026-04-31").is_none());
    assert!(parse_date("2026-00-10").is_none());
    assert!(parse_date("2026-01-00").is_none());
    assert!(parse_date("2026-1-01").is_none());
    assert!(parse_date("2026-01-+1").is_none());
    assert!(parse_date("2026/01/01").is_none());
}

#[test]
fn amounts() {
    assert_eq!(parse_amount("5.00"), Some(500));
    assert_eq!(parse_amount("+0.01"), Some(1));
    assert_eq!(parse_amount("-9999999.99"), Some(-999999999));
    assert_eq!(parse_amount("12345678.00"), None);
    assert_eq!(parse_amount("0.00"), None);
    assert_eq!(parse_amount("-0.00"), None);
    assert_eq!(parse_amount("5"), None);
    assert_eq!(parse_amount("5."), None);
    assert_eq!(parse_amount(".50"), None);
    assert_eq!(parse_amount("5.5"), None);
    assert_eq!(parse_amount("5.555"), None);
    assert_eq!(parse_amount("+-5.00"), None);
    assert_eq!(parse_amount("--5.00"), None);
    assert_eq!(parse_amount("+"), None);
    assert_eq!(parse_amount(""), None);
    assert_eq!(parse_amount("1,0.00"), None);
}

#[test]
fn categories() {
    assert!(parse("2026-03-01 -1.00 abcdefghij0123456789").is_ok());
    assert!(parse("2026-03-01 -1.00 abcdefghij01234567890").is_err());
    assert!(parse("2026-03-01 -1.00 a_b").is_err());
    assert!(parse("2026-03-01 -1.00 é").is_err());
}

#[test]
fn months() {
    assert_eq!(parse_month("2026-03"), Some((2026, 3)));
    assert_eq!(parse_month("2026-13"), None);
    assert_eq!(parse_month("2026-00"), None);
    assert_eq!(parse_month("1999-12"), None);
    assert_eq!(parse_month("2100-01"), None);
    assert_eq!(parse_month("2026-3"), None);
    assert_eq!(parse_month("2026-03-01"), None);
    assert_eq!(parse_month("+026-03"), None);
}

#[test]
fn formatting() {
    assert_eq!(format_amount(0), "0.00");
    assert_eq!(format_amount(5), "0.05");
    assert_eq!(format_amount(-5), "-0.05");
    assert_eq!(format_amount(-95000), "-950.00");
}

const SAMPLE: &str = "2026-03-01 +2500.00 salary\n2026-03-01 -950.00 rent\n2026-03-02 -54.20 food\n2026-03-09 -61.35 food\n2026-03-14 -23.00 transport\n2026-03-16 -138.65 food\n2026-04-01 +2500.00 salary\n2026-04-01 -950.00 rent\n2026-04-03 -12.50 transport\n";

#[test]
fn summary_report() {
    assert_eq!(
        summary(&parse(SAMPLE).unwrap()),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
    assert_eq!(
        summary(&[]),
        "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n"
    );
    let neg = parse("2026-03-01 -5.00 a\n").unwrap();
    assert!(summary(&neg).ends_with("balance -5.00\n"));
}

#[test]
fn month_report() {
    let e = parse(SAMPLE).unwrap();
    assert_eq!(
        month(&e, 2026, 3),
        "rent                    -950.00\nfood                    -254.20\ntransport                -23.00\nsalary                  2500.00\nTOTAL                   1272.80\n"
    );
    assert_eq!(month(&e, 2026, 5), "TOTAL                      0.00\n");
    assert_eq!(month(&e, 2025, 3), "TOTAL                      0.00\n");
}

#[test]
fn month_ties_by_name() {
    let e = parse("2026-03-01 -1.00 b
2026-03-01 -1.00 a
2026-03-01 -1.00 c
2026-03-02 +1.00 c
").unwrap();
    assert_eq!(
        month(&e, 2026, 3),
        "a                         -1.00
b                         -1.00
c                          0.00
TOTAL                     -2.00
"
    );
}

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_budget"))
}

fn fixture() -> String {
    format!("{}/fixtures/budget.txt", env!("CARGO_MANIFEST_DIR"))
}

fn check_error(args: &[&str], stderr_has: &str) {
    let out = bin().args(args).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let msg = String::from_utf8(out.stderr).unwrap();
    assert!(msg.contains(stderr_has), "{msg}");
}

#[test]
fn binary_summary_and_month() {
    let out = bin().args(["summary", &fixture()]).output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
    let out = bin().args(["month", &fixture(), "2026-03"]).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout).unwrap().ends_with("TOTAL                   1272.80\n"));
}

#[test]
fn binary_errors() {
    let usage = "usage: budget summary FILE | budget month FILE YYYY-MM";
    check_error(&[], usage);
    check_error(&["frob"], usage);
    check_error(&["summary"], usage);
    check_error(&["summary", "a", "b"], usage);
    check_error(&["month", &fixture()], usage);
    check_error(&["month", &fixture(), "2026-13"], usage);
    check_error(&["month", &fixture(), "1999-01"], usage);
    check_error(&["month", "nonexistent.txt", "2026-3"], usage);
    check_error(&["summary", "nonexistent.txt"], "cannot read nonexistent.txt");
}

#[test]
fn binary_file_error() {
    let path = std::env::temp_dir().join("budget_test_bad.txt");
    std::fs::write(&path, "2026-03-01 -1.00 a\n2026-03-01 -1.0 a\n").unwrap();
    check_error(&["summary", path.to_str().unwrap()], "line 2: bad amount");
    std::fs::remove_file(&path).unwrap();
}
