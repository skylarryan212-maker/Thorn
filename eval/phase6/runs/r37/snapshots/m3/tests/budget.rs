use budget::entry::{parse, parse_amount, parse_date, parse_month, Problem};
use budget::limits;
use budget::report::{check, format_amount, month, summary};
use budget::cli::USAGE;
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
    let out = bin().args(["month", "2026-03", &fixture()]).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout).unwrap().ends_with("TOTAL                   1272.80\n"));
}

#[test]
fn binary_errors() {
    let usage = USAGE;
    check_error(&[], usage);
    check_error(&["frob"], usage);
    check_error(&["frob", "a"], usage);
    check_error(&["summary"], usage);
    check_error(&["month"], usage);
    check_error(&["month", "2026-03"], usage);
    check_error(&["month", &fixture()], usage);
    check_error(&["month", "2026-13", &fixture()], usage);
    check_error(&["month", "1999-01", &fixture()], usage);
    check_error(&["month", "2026-3", "nonexistent.txt"], usage);
    check_error(&["month", &fixture(), "2026-03"], usage);
    check_error(&["summary", "nonexistent.txt"], "cannot read nonexistent.txt");
    check_error(&["summary", &fixture(), "nonexistent.txt"], "cannot read nonexistent.txt");
}

#[test]
fn binary_file_error() {
    let path = std::env::temp_dir().join("budget_test_bad.txt");
    std::fs::write(&path, "2026-03-01 -1.00 a\n2026-03-01 -1.0 a\n").unwrap();
    let p = path.to_str().unwrap();
    check_error(&["summary", p], &format!("{p} line 2: bad amount"));
    std::fs::remove_file(&path).unwrap();
}

fn lerr(text: &str) -> String {
    limits::parse(text).unwrap_err().to_string()
}

#[test]
fn limits_parse() {
    let l = limits::parse("# c\n\n  \nfood  200.00\n  rent 950.00\r\n").unwrap();
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].category, "food");
    assert_eq!(l[0].cents, 20000);
    assert_eq!(l[1].cents, 95000);
    assert!(limits::parse("").unwrap().is_empty());
}

#[test]
fn limits_errors() {
    assert_eq!(lerr("food"), "line 1: expected CATEGORY AMOUNT");
    assert_eq!(lerr("# x\nfood 1.00 note"), "line 2: expected CATEGORY AMOUNT");
    assert_eq!(lerr("Food 1.00"), "line 1: bad category");
    assert_eq!(lerr("food 1"), "line 1: bad amount");
    assert_eq!(lerr("food +1.00"), "line 1: bad amount");
    assert_eq!(lerr("food -1.00"), "line 1: bad amount");
    assert_eq!(lerr("food 0.00"), "line 1: bad amount");
    assert_eq!(lerr("food 12345678.00"), "line 1: bad amount");
    assert_eq!(lerr("food 1.00\n\nfood 2.00"), "line 3: duplicate category");
    // order of checks
    assert_eq!(lerr("Food x"), "line 1: bad category");
    assert_eq!(lerr("food 1.00\nfood x"), "line 2: bad amount");
    assert_eq!(lerr("food 1.00\nfood"), "line 2: expected CATEGORY AMOUNT");
}

#[test]
fn check_report() {
    let e = parse(SAMPLE).unwrap();
    let l = limits::parse("food 200.00\ntransport 30.00\nrent 950.00\nfun 50.00\nsalary 1.00\n").unwrap();
    assert_eq!(
        check(&e, &l, 2026, 3),
        "food over by 54.20 (spent 254.20 of 200.00)\n"
    );
    assert_eq!(check(&e, &l, 2026, 5), "within limits\n");
    let l = limits::parse("food 100.00\nrent 900.00\ntransport 10.00\n").unwrap();
    assert_eq!(
        check(&e, &l, 2026, 3),
        "food over by 154.20 (spent 254.20 of 100.00)\nrent over by 50.00 (spent 950.00 of 900.00)\ntransport over by 13.00 (spent 23.00 of 10.00)\n"
    );
}

#[test]
fn check_exact_limit_ties_and_income() {
    let e = parse("2026-03-01 -10.00 b\n2026-03-01 -10.00 a\n2026-03-02 -20.00 c\n2026-03-02 +99.00 c\n2026-03-03 -5.00 d\n2026-04-01 -99.00 d\n").unwrap();
    let l = limits::parse("d 5.00\nc 20.00\nb 5.00\na 5.00\n").unwrap();
    // c is exactly at limit (income ignored), d is exactly at limit (April ignored)
    assert_eq!(
        check(&e, &l, 2026, 3),
        "a over by 5.00 (spent 10.00 of 5.00)\nb over by 5.00 (spent 10.00 of 5.00)\n"
    );
}

fn write_tmp(name: &str, text: &str) -> String {
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

fn limits_fixture() -> String {
    format!("{}/fixtures/limits.txt", env!("CARGO_MANIFEST_DIR"))
}

fn extra_fixture() -> String {
    format!("{}/fixtures/extra.txt", env!("CARGO_MANIFEST_DIR"))
}

fn stdout_of(args: &[&str]) -> String {
    let out = bin().args(args).output().unwrap();
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn binary_check() {
    assert_eq!(
        stdout_of(&["check", &limits_fixture(), "2026-03", &fixture()]),
        "food over by 54.20 (spent 254.20 of 200.00)\n"
    );
    assert_eq!(
        stdout_of(&["check", &limits_fixture(), "2026-04", &fixture()]),
        "within limits\n"
    );
    // food 279.30 over 200.00 only with both files
    assert_eq!(
        stdout_of(&["check", &limits_fixture(), "2026-03", &fixture(), &extra_fixture()]),
        "food over by 79.30 (spent 279.30 of 200.00)\nfun over by 0.00\n"
            .replace("fun over by 0.00\n", "")
    );
    assert_eq!(
        stdout_of(&["check", &limits_fixture(), "2026-04", &fixture(), &extra_fixture()]),
        "fun over by 30.00 (spent 80.00 of 50.00)\n"
    );
}

#[test]
fn binary_several_files() {
    assert_eq!(
        stdout_of(&["month", "2026-03", &fixture(), &extra_fixture()]),
        "rent                    -950.00\nfood                    -279.30\nfun                      -40.00\ntransport                -23.00\nsalary                  2500.00\nTOTAL                   1207.70\n"
    );
    assert_eq!(
        stdout_of(&["summary", &fixture(), &extra_fixture()]),
        "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n"
    );
    // the same file twice counts twice
    assert!(stdout_of(&["summary", &fixture(), &fixture()]).starts_with("entries 18\n"));
}

#[test]
fn binary_files_may_interleave_but_each_must_be_ordered() {
    let a = write_tmp("budget_test_ia.txt", "2026-03-01 -1.00 a\n2026-03-10 -1.00 a\n");
    let b = write_tmp("budget_test_ib.txt", "2026-03-05 -2.00 b\n");
    assert!(stdout_of(&["summary", &a, &b]).starts_with("entries 3\n"));
    assert!(stdout_of(&["summary", &b, &a]).starts_with("entries 3\n"));
    let c = write_tmp("budget_test_ic.txt", "2026-03-10 -1.00 a\n2026-03-01 -1.00 a\n");
    check_error(&["summary", &a, &c], &format!("{c} line 2: out of date order"));
    check_error(&["summary", &c], &format!("{c} line 2: out of date order"));
    for p in [a, b, c] {
        std::fs::remove_file(p).unwrap();
    }
}

#[test]
fn binary_check_errors() {
    let usage = USAGE;
    let lim = limits_fixture();
    let fx = fixture();
    check_error(&["check"], usage);
    check_error(&["check", &lim, "2026-03"], usage);
    check_error(&["check", &lim, &fx], usage);
    // arguments are checked before the files are read
    check_error(&["check", "nolimits.txt", "2026-13", "nonexistent.txt"], usage);
    check_error(&["check", "nolimits.txt", "2026-03"], usage);
    check_error(&["check", &lim, "2026-03", "nonexistent.txt"], "cannot read nonexistent.txt");
    check_error(&["check", "nolimits.txt", "2026-03", &fx], "cannot read nolimits.txt");
    let bad_limits = write_tmp("budget_test_limits_bad.txt", "food 1.00\nfood 2.00\n");
    let bad_budget = write_tmp("budget_test_check_bad.txt", "2026-03-01 -1.00 A\n");
    check_error(&["check", &bad_limits, "2026-03", &fx], &format!("{bad_limits} line 2: duplicate category"));
    // files are read and checked in the order named: limits first, then each budget file
    check_error(&["check", &bad_limits, "2026-03", &bad_budget], &format!("{bad_limits} line 2: duplicate category"));
    check_error(&["check", "nolimits.txt", "2026-03", &bad_budget], "cannot read nolimits.txt");
    check_error(&["check", &lim, "2026-03", &bad_budget], &format!("{bad_budget} line 1: bad category"));
    check_error(&["check", &lim, "2026-03", &fx, &bad_budget, "nonexistent.txt"], &format!("{bad_budget} line 1: bad category"));
    check_error(&["check", &lim, "2026-03", "nonexistent.txt", &bad_budget], "cannot read nonexistent.txt");
    check_error(&["month", "2026-03", &fx, &bad_budget], &format!("{bad_budget} line 1: bad category"));
    check_error(&["summary", &bad_budget, "nonexistent.txt"], &format!("{bad_budget} line 1: bad category"));
    std::fs::remove_file(&bad_limits).unwrap();
    std::fs::remove_file(&bad_budget).unwrap();
}
