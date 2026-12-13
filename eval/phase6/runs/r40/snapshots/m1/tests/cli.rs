//! Runs the `budget` binary and checks stdout, stderr and the exit status.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const USAGE: &str = "usage: budget summary FILE | budget month FILE YYYY-MM";

fn fixture() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("budget.txt")
        .to_string_lossy()
        .into_owned()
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

fn assert_failure(output: &Output, message: &str) {
    assert_eq!(output.status.code(), Some(1), "exit status");
    assert!(output.stdout.is_empty(), "stdout should be empty");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(message),
        "stderr {stderr:?} should contain {message:?}"
    );
}

#[test]
fn summary_of_the_fixture() {
    let out = budget(&["summary", &fixture()]);
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
}

#[test]
fn month_of_the_fixture() {
    let out = budget(&["month", &fixture(), "2026-03"]);
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "rent                    -950.00\n\
         food                    -254.20\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1272.80\n"
    );
}

#[test]
fn month_without_entries_prints_only_total() {
    let out = budget(&["month", &fixture(), "2026-05"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("TOTAL{}0.00\n", " ".repeat(22))
    );
}

#[test]
fn no_arguments_is_a_usage_error() {
    assert_failure(&budget(&[]), USAGE);
}

#[test]
fn unknown_command_is_a_usage_error() {
    assert_failure(&budget(&["total", &fixture()]), USAGE);
    assert_failure(&budget(&["Summary", &fixture()]), USAGE);
}

#[test]
fn wrong_number_of_arguments_is_a_usage_error() {
    let file = fixture();
    assert_failure(&budget(&["summary"]), USAGE);
    assert_failure(&budget(&["summary", &file, "extra"]), USAGE);
    assert_failure(&budget(&["month", &file]), USAGE);
    assert_failure(&budget(&["month", &file, "2026-03", "extra"]), USAGE);
}

#[test]
fn bad_month_is_a_usage_error() {
    let file = fixture();
    for month in [
        "2026-00", "2026-13", "2026-3", "2026/03", "1999-01", "2100-01", "202603", "",
    ] {
        assert_failure(&budget(&["month", &file, month]), USAGE);
    }
}

#[test]
fn usage_is_checked_before_the_file_is_read() {
    assert_failure(&budget(&["month", "no/such/file.txt", "2026-13"]), USAGE);
}

#[test]
fn missing_file_is_reported_as_given() {
    for args in [
        vec!["summary", "no/such/file.txt"],
        vec!["month", "no/such/file.txt", "2026-03"],
    ] {
        assert_failure(&budget(&args), "cannot read no/such/file.txt");
    }
}

#[test]
fn a_directory_cannot_be_read() {
    let dir = env!("CARGO_MANIFEST_DIR").to_string();
    assert_failure(&budget(&["summary", &dir]), &format!("cannot read {dir}"));
}

#[test]
fn file_errors_name_the_line() {
    let path = temp_file("order", "2026-03-05 -1.00 food\n\n2026-03-04 -1.00 food\n");
    let out = budget(&["summary", &path]);
    fs::remove_file(&path).unwrap();
    assert_failure(&out, "error: line 3: out of date order");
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
        assert_failure(&out, message);
    }
}

#[test]
fn month_reads_the_file_too() {
    let path = temp_file("month-bad", "2026-03-01 -1.00 food\nbroken\n");
    let out = budget(&["month", &path, "2026-03"]);
    fs::remove_file(&path).unwrap();
    assert_failure(&out, "error: line 2: expected DATE AMOUNT CATEGORY");
}

#[test]
fn comments_blank_lines_and_notes_are_skipped() {
    let path = temp_file(
        "notes",
        "# a comment\n\n2026-01-01 +100.00 pay  day one\n2026-01-01   -30.50 food\n",
    );
    let out = budget(&["summary", &path]);
    fs::remove_file(&path).unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "entries 2\nincome 100.00\nspending 30.50\nbalance 69.50\n"
    );
}

#[test]
fn an_amount_with_one_decimal_place_is_a_bad_amount() {
    let path = temp_file("one-decimal", "2026-01-01 -30.5 food\n");
    let out = budget(&["summary", &path]);
    fs::remove_file(&path).unwrap();
    assert_failure(&out, "error: line 1: bad amount");
}

#[test]
fn an_empty_file_summarises_to_zero() {
    let path = temp_file("empty", "");
    let out = budget(&["summary", &path]);
    fs::remove_file(&path).unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n"
    );
}
