//! End-to-end tests that run the built `budget` binary.

use std::path::PathBuf;
use std::process::{Command, Output};

const USAGE_LINE: &str = "error: usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...\n";

fn budget(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_budget"))
        .args(args)
        .output()
        .expect("failed to run budget")
}

fn fixture() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/budget.txt").to_string()
}

fn extra() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/extra.txt").to_string()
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

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn assert_usage_error(args: &[&str]) {
    let out = budget(args);
    assert_eq!(out.status.code(), Some(1), "args {args:?}");
    assert!(out.stdout.is_empty(), "args {args:?} wrote to stdout");
    assert_eq!(stderr(&out), USAGE_LINE, "args {args:?}");
}

/// Asserts a failure: exit 1, nothing on stdout, and the given stderr.
fn assert_error(args: &[&str], expected: &str) {
    let out = budget(args);
    assert_eq!(out.status.code(), Some(1), "args {args:?}");
    assert!(out.stdout.is_empty(), "args {args:?} wrote to stdout");
    assert_eq!(stderr(&out), expected, "args {args:?}");
}

#[test]
fn summary_prints_the_totals() {
    let out = budget(&["summary", &fixture()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn summary_covers_all_the_files() {
    let out = budget(&["summary", &fixture(), &extra()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n"
    );
}

#[test]
fn month_prints_each_category_and_the_total() {
    let out = budget(&["month", "2026-03", &fixture()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "rent                    -950.00\n\
         food                    -254.20\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1272.80\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn month_covers_all_the_files() {
    let out = budget(&["month", "2026-03", &fixture(), &extra()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "rent                    -950.00\n\
         food                    -279.30\n\
         fun                      -40.00\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1207.70\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn month_without_entries_prints_only_total() {
    let out = budget(&["month", "2026-05", &fixture()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "TOTAL                      0.00\n");
}

#[test]
fn same_file_given_twice_counts_twice() {
    let out = budget(&["summary", &extra(), &extra()]);
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).starts_with("entries 6\n"), "{}", stdout(&out));
}

#[test]
fn files_may_interleave_but_each_must_be_in_order() {
    let a = write_file(
        "interleave-a.txt",
        b"2026-03-01 -1.00 food\n2026-03-10 -1.00 food\n",
    );
    let b = write_file("interleave-b.txt", b"2026-03-05 -2.00 fun\n");
    let out = budget(&["month", "2026-03", &a, &b]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        [
            format!("{:<20} {:>10}\n", "food", "-2.00"),
            format!("{:<20} {:>10}\n", "fun", "-2.00"),
            format!("{:<20} {:>10}\n", "TOTAL", "-4.00"),
        ]
        .concat()
    );

    let unordered = write_file(
        "interleave-c.txt",
        b"2026-03-10 -1.00 food\n2026-03-02 -1.00 food\n",
    );
    assert_error(
        &["summary", &a, &b, &unordered],
        &format!("error: {unordered} line 2: out of date order\n"),
    );
}

#[test]
fn usage_errors_exit_with_status_one() {
    let f = fixture();
    let l = limits_fixture();
    assert_usage_error(&[]);
    assert_usage_error(&["list", &f]);
    assert_usage_error(&["summary"]);
    assert_usage_error(&["month"]);
    assert_usage_error(&["month", "2026-03"]);
    assert_usage_error(&["month", "2026-3", &f]);
    assert_usage_error(&["month", "2026-00", &f]);
    assert_usage_error(&["month", "2026-13", &f]);
    assert_usage_error(&["month", "1999-12", &f]);
    assert_usage_error(&["month", "2100-01", &f]);
    assert_usage_error(&["month", "2026/03", &f]);
    assert_usage_error(&["month", &f, "2026-03"]);
    assert_usage_error(&["check"]);
    assert_usage_error(&["check", &l]);
    assert_usage_error(&["check", &l, "2026-03"]);
    assert_usage_error(&["check", &l, "2026-3", &f]);
    assert_usage_error(&["check", &l, "2026-13", &f]);
    assert_usage_error(&["check", &l, "2100-01", &f]);
    assert_usage_error(&["check", &f, &l, "2026-03"]);
}

#[test]
fn bad_month_is_a_usage_error_even_when_the_files_are_missing() {
    assert_usage_error(&["month", "2026-13", "no-such-file-for-budget.txt"]);
    assert_usage_error(&[
        "check",
        "no-such-limits-for-budget.txt",
        "2026-13",
        "no-such-file-for-budget.txt",
    ]);
}

#[test]
fn check_prints_over_limit_categories() {
    let out = budget(&["check", &limits_fixture(), "2026-03", &fixture()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "food over by 54.20 (spent 254.20 of 200.00)\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn check_covers_all_the_files() {
    let out = budget(&["check", &limits_fixture(), "2026-03", &fixture(), &extra()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "food over by 79.30 (spent 279.30 of 200.00)\n"
    );
}

#[test]
fn check_prints_within_limits_when_nothing_is_over() {
    let out = budget(&["check", &limits_fixture(), "2026-04", &fixture()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "within limits\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn check_reads_the_limits_file_before_the_budget_files() {
    // Both files are broken; the limits file is named first, so its error comes first.
    let limits = write_file("check-order-limits.txt", b"rent 9.5\n");
    let budget_file = write_file("check-order-budget.txt", b"2026-13-01 -1.00 food\n");
    assert_error(
        &["check", &limits, "2026-03", &budget_file],
        &format!("error: {limits} line 1: bad amount\n"),
    );
}

#[test]
fn check_reports_a_missing_limits_file_as_given() {
    assert_error(
        &[
            "check",
            "no-such-limits-for-budget.txt",
            "2026-03",
            &fixture(),
        ],
        "error: cannot read no-such-limits-for-budget.txt\n",
    );
}

#[test]
fn check_with_missing_limits_and_budget_reports_limits_first() {
    assert_error(
        &[
            "check",
            "no-such-limits-for-budget.txt",
            "2026-03",
            "no-such-file-for-budget.txt",
        ],
        "error: cannot read no-such-limits-for-budget.txt\n",
    );
}

#[test]
fn check_reports_a_bad_limits_line_with_its_path() {
    let limits = write_file("check-bad-limits.txt", b"food 200.00\nrent 9.5\n");
    assert_error(
        &["check", &limits, "2026-03", &fixture()],
        &format!("error: {limits} line 2: bad amount\n"),
    );
}

#[test]
fn missing_file_is_reported_as_given() {
    assert_error(
        &["summary", "no-such-file-for-budget.txt"],
        "error: cannot read no-such-file-for-budget.txt\n",
    );
}

#[test]
fn missing_second_file_is_reported_after_the_first_is_read() {
    assert_error(
        &["summary", &fixture(), "no-such-file-for-budget.txt"],
        "error: cannot read no-such-file-for-budget.txt\n",
    );
}

#[test]
fn first_bad_file_in_the_order_named_is_reported() {
    let first = write_file("first-bad.txt", b"2026-03-01 -1.00 Food\n");
    let second = write_file("second-bad.txt", b"2026-13-01 -1.00 food\n");
    assert_error(
        &["summary", &first, &second],
        &format!("error: {first} line 1: bad category\n"),
    );
}

#[test]
fn directory_is_reported_as_unreadable() {
    let dir = env!("CARGO_TARGET_TMPDIR");
    assert_error(&["summary", dir], &format!("error: cannot read {dir}\n"));
}

#[test]
fn bad_line_is_reported_with_its_path_for_both_commands() {
    let path = write_file(
        "bad-line.txt",
        b"2026-03-01 -5.00 food\n2026-03-02 5 food\n2026-03-03 -1.00 food\n",
    );
    assert_error(
        &["summary", &path],
        &format!("error: {path} line 2: bad amount\n"),
    );
    assert_error(
        &["month", "2026-03", &path],
        &format!("error: {path} line 2: bad amount\n"),
    );
}

#[test]
fn out_of_order_file_is_an_error() {
    let path = write_file(
        "out-of-order.txt",
        b"2026-03-05 -5.00 food\n2026-03-04 -1.00 food\n",
    );
    assert_error(
        &["summary", &path],
        &format!("error: {path} line 2: out of date order\n"),
    );
}

#[test]
fn non_utf8_bytes_in_a_comment_are_ignored() {
    let path = write_file("latin1-comment.txt", b"# caf\xe9\n2026-03-01 -5.00 food\n");
    let out = budget(&["summary", &path]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "entries 1\nincome 0.00\nspending 5.00\nbalance -5.00\n"
    );
}

#[test]
fn empty_file_gives_zero_totals() {
    let path = write_file("empty.txt", b"");
    let out = budget(&["summary", &path]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n"
    );
}
