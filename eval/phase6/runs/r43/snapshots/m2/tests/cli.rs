//! End-to-end tests that run the built `budget` binary.

use std::path::PathBuf;
use std::process::{Command, Output};

const USAGE_LINE: &str = "error: usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM\n";

fn budget(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_budget"))
        .args(args)
        .output()
        .expect("failed to run budget")
}

fn fixture() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/budget.txt").to_string()
}

fn limits_fixture() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/limits.txt").to_string()
}

/// Writes a test file under the project's target directory and returns its path.
fn write_file(name: &str, contents: &[u8]) -> String {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, contents).expect("write test file");
    path.to_string_lossy().into_owned()
}

fn assert_usage_error(args: &[&str]) {
    let out = budget(args);
    assert_eq!(out.status.code(), Some(1), "args {args:?}");
    assert!(out.stdout.is_empty(), "args {args:?} wrote to stdout");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        USAGE_LINE,
        "args {args:?}"
    );
}

#[test]
fn summary_prints_the_totals() {
    let out = budget(&["summary", &fixture()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn month_prints_each_category_and_the_total() {
    let out = budget(&["month", &fixture(), "2026-03"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "rent                    -950.00\n\
         food                    -254.20\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1272.80\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn month_without_entries_prints_only_total() {
    let out = budget(&["month", &fixture(), "2026-05"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "TOTAL                      0.00\n"
    );
}

#[test]
fn usage_errors_exit_with_status_one() {
    let f = fixture();
    assert_usage_error(&[]);
    assert_usage_error(&["list", &f]);
    assert_usage_error(&["summary"]);
    assert_usage_error(&["summary", &f, "extra"]);
    assert_usage_error(&["month", &f]);
    assert_usage_error(&["month", &f, "2026-03", "extra"]);
    assert_usage_error(&["month", &f, "2026-3"]);
    assert_usage_error(&["month", &f, "2026-00"]);
    assert_usage_error(&["month", &f, "2026-13"]);
    assert_usage_error(&["month", &f, "1999-12"]);
    assert_usage_error(&["month", &f, "2100-01"]);
    assert_usage_error(&["month", &f, "2026/03"]);
    assert_usage_error(&["check", &f, &limits_fixture()]);
    assert_usage_error(&["check", &f, &limits_fixture(), "2026-03", "extra"]);
    assert_usage_error(&["check", &f, &limits_fixture(), "2026-3"]);
    assert_usage_error(&["check", &f, &limits_fixture(), "2026-13"]);
    assert_usage_error(&["check", &f, &limits_fixture(), "2100-01"]);
    assert_usage_error(&["check", &f, "2026-03"]);
}

#[test]
fn bad_month_is_a_usage_error_even_when_the_file_is_missing() {
    assert_usage_error(&["month", "no-such-file-for-budget.txt", "2026-13"]);
    assert_usage_error(&[
        "check",
        "no-such-file-for-budget.txt",
        "no-such-limits-for-budget.txt",
        "2026-13",
    ]);
}

#[test]
fn check_prints_over_limit_categories() {
    let out = budget(&["check", &fixture(), &limits_fixture(), "2026-03"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "food over by 54.20 (spent 254.20 of 200.00)\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn check_prints_within_limits_when_nothing_is_over() {
    let out = budget(&["check", &fixture(), &limits_fixture(), "2026-04"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "within limits\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn check_reads_the_budget_file_before_the_limits_file() {
    // Both files are broken and missing; the budget file's error comes first.
    let bad_budget = write_file("check-bad-budget.txt", b"2026-13-01 -1.00 food\n");
    let out = budget(&[
        "check",
        &bad_budget,
        "no-such-limits-for-budget.txt",
        "2026-03",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: line 1: bad date\n"
    );
}

#[test]
fn check_reports_a_missing_limits_file_as_given() {
    let out = budget(&[
        "check",
        &fixture(),
        "no-such-limits-for-budget.txt",
        "2026-03",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: cannot read no-such-limits-for-budget.txt\n"
    );
}

#[test]
fn check_reports_a_bad_limits_line() {
    let limits = write_file("check-bad-limits.txt", b"food 200.00\nrent 9.5\n");
    let out = budget(&["check", &fixture(), &limits, "2026-03"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: limits line 2: bad amount\n"
    );
}

#[test]
fn check_with_a_missing_budget_file_reports_it_first() {
    let out = budget(&[
        "check",
        "no-such-file-for-budget.txt",
        "no-such-limits-for-budget.txt",
        "2026-03",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: cannot read no-such-file-for-budget.txt\n"
    );
}

#[test]
fn missing_file_is_reported_as_given() {
    let out = budget(&["summary", "no-such-file-for-budget.txt"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: cannot read no-such-file-for-budget.txt\n"
    );
}

#[test]
fn directory_is_reported_as_unreadable() {
    let dir = env!("CARGO_TARGET_TMPDIR");
    let out = budget(&["summary", dir]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("error: cannot read {dir}\n")
    );
}

#[test]
fn bad_line_is_reported_for_both_commands() {
    let path = write_file(
        "bad-line.txt",
        b"2026-03-01 -5.00 food\n2026-03-02 5 food\n2026-03-03 -1.00 food\n",
    );
    for args in [vec!["summary", &path], vec!["month", &path, "2026-03"]] {
        let out = budget(&args);
        assert_eq!(out.status.code(), Some(1), "args {args:?}");
        assert!(out.stdout.is_empty(), "args {args:?} wrote to stdout");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            "error: line 2: bad amount\n",
            "args {args:?}"
        );
    }
}

#[test]
fn out_of_order_file_is_an_error() {
    let path = write_file(
        "out-of-order.txt",
        b"2026-03-05 -5.00 food\n2026-03-04 -1.00 food\n",
    );
    let out = budget(&["summary", &path]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: line 2: out of date order\n"
    );
}

#[test]
fn non_utf8_bytes_in_a_comment_are_ignored() {
    let path = write_file("latin1-comment.txt", b"# caf\xe9\n2026-03-01 -5.00 food\n");
    let out = budget(&["summary", &path]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "entries 1\nincome 0.00\nspending 5.00\nbalance -5.00\n"
    );
}

#[test]
fn empty_file_gives_zero_totals() {
    let path = write_file("empty.txt", b"");
    let out = budget(&["summary", &path]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n"
    );
}
