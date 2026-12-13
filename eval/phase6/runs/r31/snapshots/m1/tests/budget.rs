use budget::entry::{parse_amount, valid_date};
use budget::*;

fn parse(text: &str) -> Result<Vec<Entry>, String> {
    parse_budget(text)
}

#[test]
fn amounts() {
    assert_eq!(parse_amount("+2500.00"), Some(250000));
    assert_eq!(parse_amount("-0.05"), Some(-5));
    assert_eq!(parse_amount("12.34"), Some(1234));
    assert_eq!(parse_amount("9999999.99"), Some(999999999));
    for bad in ["", "+", "0.00", "-0.00", "+0.00", "1", "1.5", "1.500", ".50", "12345678.00", "--1.00", "1,00", "+-1.00", "1.0a", "a.00", "1.00 "] {
        assert_eq!(parse_amount(bad), None, "{bad:?}");
    }
}

#[test]
fn dates() {
    for ok in ["2000-01-01", "2099-12-31", "2024-02-29", "2000-02-29", "2026-04-30"] {
        assert!(valid_date(ok), "{ok}");
    }
    for bad in ["1999-12-31", "2100-01-01", "2026-02-29", "2100-02-29", "2026-04-31", "2026-13-01", "2026-00-10", "2026-01-00", "2026-1-01", "2026-01-1", "20260101", "2026/01/01", "+026-01-01", "2026-01-011", ""] {
        assert!(!valid_date(bad), "{bad}");
    }
}

#[test]
fn parses_entries_notes_and_ignored_lines() {
    let e = parse("# c\n\n   \n2026-03-01   +2500.00  salary March pay\n  # indented comment\n2026-03-01 -1.00 a-1 # x\n").unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!(e[0], Entry { date: "2026-03-01".into(), cents: 250000, category: "salary".into() });
    assert_eq!(e[1].cents, -100);
    assert_eq!(parse("").unwrap(), vec![]);
}

#[test]
fn crlf_lines() {
    assert_eq!(parse("2026-03-01 +1.00 a\r\n2026-03-02 -1.00 b\r\n").unwrap().len(), 2);
}

#[test]
fn line_errors() {
    let cases = [
        ("2026-03-01 +1.00", "line 1: expected DATE AMOUNT CATEGORY"),
        ("x", "line 1: expected DATE AMOUNT CATEGORY"),
        ("2026-03-01\t+1.00\ta", "line 1: expected DATE AMOUNT CATEGORY"),
        ("2026-02-30 +1.00 a", "line 1: bad date"),
        ("bad 0.00 A", "line 1: bad date"),
        ("2026-02-03 0.00 a", "line 1: bad amount"),
        ("2026-02-03 1.0 A", "line 1: bad amount"),
        ("2026-02-03 1.00 A", "line 1: bad category"),
        ("2026-02-03 1.00 a_b", "line 1: bad category"),
        ("2026-02-03 1.00 abcdefghijklmnopqrstu", "line 1: bad category"),
        ("# c\n\n2026-02-03 1.00 é", "line 3: bad category"),
    ];
    for (text, want) in cases {
        assert_eq!(parse(text).unwrap_err(), want, "{text:?}");
    }
    assert!(parse("2026-02-03 1.00 abcdefghijklmnopqrst").is_ok());
    assert!(parse("2026-02-03 1.00 -").is_ok());
}

#[test]
fn date_order() {
    assert!(parse("2026-03-02 1.00 a\n2026-03-02 1.00 a\n2026-03-03 1.00 a").is_ok());
    assert_eq!(
        parse("2026-03-02 1.00 a\n# x\n2026-03-01 1.00 a").unwrap_err(),
        "line 3: out of date order"
    );
    assert_eq!(parse("2026-03-02 1.00 a\n2026-03-01 1.00 A").unwrap_err(), "line 2: bad category");
    assert_eq!(parse("2026-03-02 1.00 a\n2026-03-01 x\n2026-13-01 1.00 a").unwrap_err(), "line 2: expected DATE AMOUNT CATEGORY");
}

#[test]
fn formatting() {
    assert_eq!(format_cents(0), "0.00");
    assert_eq!(format_cents(5), "0.05");
    assert_eq!(format_cents(-5), "-0.05");
    assert_eq!(format_cents(-123456), "-1234.56");
}

const FIXTURE: &str = include_str!("../fixtures/budget.txt");

#[test]
fn summary_of_fixture() {
    let e = parse(FIXTURE).unwrap();
    assert_eq!(
        summary_report(&e),
        "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n"
    );
    assert_eq!(summary_report(&[]), "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n");
}

#[test]
fn negative_balance() {
    let e = parse("2026-01-01 +1.00 a\n2026-01-01 -3.50 b").unwrap();
    assert!(summary_report(&e).ends_with("spending 3.50\nbalance -2.50\n"));
}

#[test]
fn month_of_fixture() {
    let e = parse(FIXTURE).unwrap();
    assert_eq!(
        month_report(&e, "2026-03"),
        "rent                    -950.00\n\
         food                    -254.20\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1272.80\n"
    );
    assert_eq!(month_report(&e, "2026-05"), "TOTAL                      0.00\n");
    assert_eq!(month_report(&e, "2025-03"), "TOTAL                      0.00\n");
}

#[test]
fn month_ties_by_name() {
    let e = parse("2026-01-01 -1.00 b\n2026-01-02 -1.00 a\n2026-01-03 +1.00 c\n2026-01-04 -1.00 c").unwrap();
    assert_eq!(
        month_report(&e, "2026-01"),
        "a                         -1.00\nb                         -1.00\nc                          0.00\nTOTAL                     -2.00\n"
    );
}

#[test]
fn months() {
    for ok in ["2000-01", "2099-12", "2026-03"] {
        assert!(valid_month(ok), "{ok}");
    }
    for bad in ["1999-12", "2100-01", "2026-00", "2026-13", "2026-3", "2026-03-01", "202603", "26-03", "", "+026-03", "2026_03"] {
        assert!(!valid_month(bad), "{bad}");
    }
}

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn fake(name: &str) -> Option<String> {
    (name == "f").then(|| "2026-03-01 -1.00 a\n".to_string())
}

#[test]
fn run_dispatch() {
    assert_eq!(run(&args(&["summary", "f"]), fake).unwrap(), "entries 1\nincome 0.00\nspending 1.00\nbalance -1.00\n");
    assert!(run(&args(&["month", "f", "2026-03"]), fake).unwrap().contains("TOTAL"));
    assert_eq!(run(&args(&["summary", "g"]), fake).unwrap_err(), "cannot read g");
    for bad in [&[][..], &["summary"], &["summary", "f", "x"], &["month", "f"], &["month", "f", "2026-13"], &["month", "f", "2026-03", "x"], &["other", "f"], &["month", "g", "bad"]] {
        assert_eq!(run(&args(bad), fake).unwrap_err(), USAGE, "{bad:?}");
    }
}
