//! Runs the `budget` binary and checks stdout, stderr and the exit status.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const USAGE: &str = "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

fn fixture_path(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

fn fixture() -> String {
    fixture_path("budget.txt")
}

fn extra() -> String {
    fixture_path("extra.txt")
}

fn limits_fixture() -> String {
    fixture_path("limits.txt")
}

fn budget(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_budget"))
        .args(args)
        .output()
        .expect("run budget")
}

/// Writes `text` to a file under Cargo's test scratch directory (inside `target/`)
/// and returns its path.
fn temp_file(name: &str, text: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(&dir).expect("create scratch dir");
    let path = dir.join(format!("budget-{name}.txt"));
    fs::write(&path, text).expect("write temp file");
    path.to_string_lossy().into_owned()
}

/// Asserts a failed run: exit status 1, nothing on stdout, and exactly
/// `error: MESSAGE` on stderr.
fn assert_error(output: &Output, message: &str) {
    assert_eq!(output.status.code(), Some(1), "exit status");
    assert!(output.stdout.is_empty(), "stdout should be empty");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr, format!("error: {message}\n"));
}

fn stdout(output: Output) -> String {
    assert!(output.status.success(), "exit status");
    assert!(output.stderr.is_empty(), "stderr should be empty");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn summary_of_the_fixture() {
    assert_eq!(
        stdout(budget(&["summary", &fixture()])),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
}

#[test]
fn summary_of_several_files() {
    assert_eq!(
        stdout(budget(&["summary", &fixture(), &extra()])),
        "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n"
    );
}

#[test]
fn month_of_the_fixture() {
    assert_eq!(
        stdout(budget(&["month", "2026-03", &fixture()])),
        "rent                    -950.00\n\
         food                    -254.20\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1272.80\n"
    );
}

#[test]
fn month_of_several_files() {
    assert_eq!(
        stdout(budget(&["month", "2026-03", &fixture(), &extra()])),
        "rent                    -950.00\n\
         food                    -279.30\n\
         fun                      -40.00\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1207.70\n"
    );
}

#[test]
fn month_without_entries_prints_only_total() {
    assert_eq!(
        stdout(budget(&["month", "2026-05", &fixture()])),
        format!("TOTAL{}0.00\n", " ".repeat(22))
    );
}

#[test]
fn files_may_be_given_in_any_order() {
    assert_eq!(
        stdout(budget(&["month", "2026-03", &extra(), &fixture()])),
        stdout(budget(&["month", "2026-03", &fixture(), &extra()])),
    );
}

#[test]
fn no_arguments_is_a_usage_error() {
    assert_error(&budget(&[]), USAGE);
}

#[test]
fn unknown_command_is_a_usage_error() {
    assert_error(&budget(&["total", &fixture()]), USAGE);
    assert_error(&budget(&["Summary", &fixture()]), USAGE);
}

#[test]
fn wrong_number_of_arguments_is_a_usage_error() {
    let file = fixture();
    let limits = limits_fixture();
    // summary needs at least one file.
    assert_error(&budget(&["summary"]), USAGE);
    // month needs a month and at least one file.
    assert_error(&budget(&["month"]), USAGE);
    assert_error(&budget(&["month", "2026-03"]), USAGE);
    // check needs limits, a month and at least one file.
    assert_error(&budget(&["check"]), USAGE);
    assert_error(&budget(&["check", &limits]), USAGE);
    assert_error(&budget(&["check", &limits, "2026-03"]), USAGE);
    // Arguments in the old order are not accepted.
    assert_error(&budget(&["month", &file, "2026-03"]), USAGE);
    assert_error(&budget(&["check", &file, &limits, "2026-03"]), USAGE);
}

#[test]
fn bad_month_is_a_usage_error() {
    let file = fixture();
    let limits = limits_fixture();
    for month in [
        "2026-00", "2026-13", "2026-3", "2026/03", "1999-01", "2100-01", "202603", "",
    ] {
        assert_error(&budget(&["month", month, &file]), USAGE);
        assert_error(&budget(&["check", &limits, month, &file]), USAGE);
    }
}

#[test]
fn usage_is_checked_before_any_file_is_read() {
    assert_error(&budget(&["month", "2026-13", "no/such/file.txt"]), USAGE);
    assert_error(
        &budget(&["check", "no/such/limits.txt", "2026-13", "no/such/file.txt"]),
        USAGE,
    );
}

#[test]
fn missing_file_is_reported_as_given() {
    assert_error(
        &budget(&["summary", "no/such/file.txt"]),
        "cannot read no/such/file.txt",
    );
    assert_error(
        &budget(&["month", "2026-03", "no/such/file.txt"]),
        "cannot read no/such/file.txt",
    );
}

#[test]
fn a_missing_second_file_is_reported_after_the_first_is_read() {
    assert_error(
        &budget(&["summary", &fixture(), "no/such/second.txt"]),
        "cannot read no/such/second.txt",
    );
}

#[test]
fn a_directory_cannot_be_read() {
    let dir = env!("CARGO_MANIFEST_DIR").to_string();
    assert_error(&budget(&["summary", &dir]), &format!("cannot read {dir}"));
}

#[test]
fn file_errors_name_the_file_as_given_and_the_line() {
    let path = temp_file("order", "2026-03-05 -1.00 food\n\n2026-03-04 -1.00 food\n");
    let out = budget(&["summary", &path]);
    fs::remove_file(&path).unwrap();
    assert_error(&out, &format!("{path} line 3: out of date order"));
}

#[test]
fn each_file_error_kind_is_reported() {
    let cases = [
        (
            "2026-03-01 -1.00\n",
            "line 1: expected DATE AMOUNT CATEGORY",
        ),
        ("2026-02-29 -1.00 food\n", "line 1: bad date"),
        ("2026-03-01 0.00 food\n", "line 1: bad amount"),
        ("2026-03-01 -1.00 Food\n", "line 1: bad category"),
    ];
    for (i, (text, message)) in cases.iter().enumerate() {
        let path = temp_file(&format!("kind{i}"), text);
        let out = budget(&["summary", &path]);
        fs::remove_file(&path).unwrap();
        assert_error(&out, &format!("{path} {message}"));
    }
}

#[test]
fn month_reads_the_file_too() {
    let path = temp_file("month-bad", "2026-03-01 -1.00 food\nbroken\n");
    let out = budget(&["month", "2026-03", &path]);
    fs::remove_file(&path).unwrap();
    assert_error(
        &out,
        &format!("{path} line 2: expected DATE AMOUNT CATEGORY"),
    );
}

#[test]
fn an_error_in_a_later_file_names_that_file() {
    let bad = temp_file(
        "second-bad",
        "2026-03-30 -1.00 food\n2026-03-29 -1.00 food\n",
    );
    let out = budget(&["summary", &fixture(), &bad]);
    fs::remove_file(&bad).unwrap();
    assert_error(&out, &format!("{bad} line 2: out of date order"));
}

#[test]
fn the_first_bad_file_named_is_the_one_reported() {
    let first = temp_file("first-bad", "bad line\n");
    let second = temp_file("second-also-bad", "also bad\n");
    let out = budget(&["summary", &first, &second]);
    fs::remove_file(&first).unwrap();
    fs::remove_file(&second).unwrap();
    assert_error(
        &out,
        &format!("{first} line 1: expected DATE AMOUNT CATEGORY"),
    );
}

#[test]
fn files_may_interleave_in_date() {
    // Each file is in order by itself; together they are not.
    let early = temp_file(
        "interleave-early",
        "2026-03-10 -1.00 food\n2026-03-20 -1.00 food\n",
    );
    let late = temp_file("interleave-late", "2026-03-15 -2.00 food\n");
    let out = stdout(budget(&["summary", &early, &late]));
    fs::remove_file(&early).unwrap();
    fs::remove_file(&late).unwrap();
    assert_eq!(
        out,
        "entries 3\nincome 0.00\nspending 4.00\nbalance -4.00\n"
    );
}

#[test]
fn comments_blank_lines_and_notes_are_skipped() {
    let path = temp_file(
        "notes",
        "# a comment\n\n2026-01-01 +100.00 pay  day one\n2026-01-01   -30.50 food\n",
    );
    let out = stdout(budget(&["summary", &path]));
    fs::remove_file(&path).unwrap();
    assert_eq!(
        out,
        "entries 2\nincome 100.00\nspending 30.50\nbalance 69.50\n"
    );
}

#[test]
fn an_amount_with_one_decimal_place_is_a_bad_amount() {
    let path = temp_file("one-decimal", "2026-01-01 -30.5 food\n");
    let out = budget(&["summary", &path]);
    fs::remove_file(&path).unwrap();
    assert_error(&out, &format!("{path} line 1: bad amount"));
}

#[test]
fn an_empty_file_summarises_to_zero() {
    let path = temp_file("empty", "");
    let out = stdout(budget(&["summary", &path]));
    fs::remove_file(&path).unwrap();
    assert_eq!(out, "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n");
}

#[test]
fn check_of_the_fixture() {
    assert_eq!(
        stdout(budget(&["check", &limits_fixture(), "2026-03", &fixture()])),
        "food over by 54.20 (spent 254.20 of 200.00)\n"
    );
}

#[test]
fn check_of_several_files() {
    assert_eq!(
        stdout(budget(&[
            "check",
            &limits_fixture(),
            "2026-03",
            &fixture(),
            &extra()
        ])),
        "food over by 79.30 (spent 279.30 of 200.00)\n"
    );
}

#[test]
fn check_within_limits() {
    // April in the fixture: rent is exactly at its limit, transport is under.
    assert_eq!(
        stdout(budget(&["check", &limits_fixture(), "2026-04", &fixture()])),
        "within limits\n"
    );
}

#[test]
fn check_finds_an_over_limit_in_an_extra_file() {
    // April in the extra file: 80.00 of fun against a limit of 50.00.
    assert_eq!(
        stdout(budget(&[
            "check",
            &limits_fixture(),
            "2026-04",
            &fixture(),
            &extra()
        ])),
        "fun over by 30.00 (spent 80.00 of 50.00)\n"
    );
}

#[test]
fn check_of_a_month_without_entries_is_within_limits() {
    assert_eq!(
        stdout(budget(&["check", &limits_fixture(), "2026-05", &fixture()])),
        "within limits\n"
    );
}

#[test]
fn check_lists_several_categories_largest_excess_first() {
    let limits = temp_file(
        "check-several",
        "food 10.00\ntransport 20.00\nrent 1000.00\n",
    );
    let out = stdout(budget(&["check", &limits, "2026-03", &fixture()]));
    fs::remove_file(&limits).unwrap();
    assert_eq!(
        out,
        "food over by 244.20 (spent 254.20 of 10.00)\n\
         transport over by 3.00 (spent 23.00 of 20.00)\n"
    );
}

#[test]
fn missing_limits_file_is_reported_as_given() {
    assert_error(
        &budget(&["check", "no/such/limits.txt", "2026-03", &fixture()]),
        "cannot read no/such/limits.txt",
    );
}

#[test]
fn the_limits_file_is_read_before_the_budget_files() {
    // Both are missing; the limits file is named first on the command line.
    assert_error(
        &budget(&[
            "check",
            "no/such/limits.txt",
            "2026-03",
            "no/such/budget.txt",
        ]),
        "cannot read no/such/limits.txt",
    );
}

#[test]
fn a_limits_error_comes_before_a_budget_file_error() {
    let limits = temp_file("check-limits-first", "food 1.00\nfood 2.00\n");
    let budget_file = temp_file("check-budget-second", "2026-03-01 -1.00\n");
    let out = budget(&["check", &limits, "2026-03", &budget_file]);
    fs::remove_file(&limits).unwrap();
    fs::remove_file(&budget_file).unwrap();
    assert_error(&out, &format!("{limits} line 2: duplicate category"));
}

#[test]
fn a_budget_file_error_is_reported_when_the_limits_are_fine() {
    let budget_file = temp_file("check-budget-bad", "2026-03-01 -1.00\n");
    let out = budget(&["check", &limits_fixture(), "2026-03", &budget_file]);
    fs::remove_file(&budget_file).unwrap();
    assert_error(
        &out,
        &format!("{budget_file} line 1: expected DATE AMOUNT CATEGORY"),
    );
}

#[test]
fn a_limits_file_error_is_reported_with_its_line() {
    let limits = temp_file("check-limits-dup", "food 1.00\n# ok\nfood 2.00\n");
    let out = budget(&["check", &limits, "2026-03", &fixture()]);
    fs::remove_file(&limits).unwrap();
    assert_error(&out, &format!("{limits} line 3: duplicate category"));
}

#[test]
fn limits_file_problems_are_reported() {
    let cases = [
        ("food\n", "line 1: expected CATEGORY AMOUNT"),
        ("Food 1.00\n", "line 1: bad category"),
        ("food -1.00\n", "line 1: bad amount"),
    ];
    for (i, (text, message)) in cases.iter().enumerate() {
        let limits = temp_file(&format!("check-limit-kind{i}"), text);
        let out = budget(&["check", &limits, "2026-03", &fixture()]);
        fs::remove_file(&limits).unwrap();
        assert_error(&out, &format!("{limits} {message}"));
    }
}
