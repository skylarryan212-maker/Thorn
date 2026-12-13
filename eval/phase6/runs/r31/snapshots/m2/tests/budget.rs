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

fn limits(text: &str) -> std::collections::BTreeMap<String, i64> {
    parse_limits(text).unwrap()
}

#[test]
fn limits_parse() {
    let l = limits("# c\n\n  \nfood 200.00\n  transport   30.00\n");
    assert_eq!(l.len(), 2);
    assert_eq!(l["food"], 20000);
    assert_eq!(l["transport"], 3000);
    assert!(parse_limits("").unwrap().is_empty());
    assert!(parse_limits("a 9999999.99\n- 0.01").is_ok());
}

#[test]
fn limits_errors() {
    let cases = [
        ("food", "limits line 1: expected CATEGORY AMOUNT"),
        ("food 1.00 note", "limits line 1: expected CATEGORY AMOUNT"),
        ("# c\n\nfood\t1.00", "limits line 3: expected CATEGORY AMOUNT"),
        ("Food 1.00", "limits line 1: bad category"),
        ("Food x", "limits line 1: bad category"),
        ("abcdefghijklmnopqrstu 1.00", "limits line 1: bad category"),
        ("food 0.00", "limits line 1: bad amount"),
        ("food +1.00", "limits line 1: bad amount"),
        ("food -1.00", "limits line 1: bad amount"),
        ("food 1", "limits line 1: bad amount"),
        ("food 1.0", "limits line 1: bad amount"),
        ("food 12345678.00", "limits line 1: bad amount"),
        ("food 1.00\nfood 2.00", "limits line 2: duplicate category"),
        ("food 1.00\nfood 0.00", "limits line 2: bad amount"),
        ("food 1.00\nrent 2.00\n\nfood x", "limits line 4: bad amount"),
    ];
    for (text, want) in cases {
        assert_eq!(parse_limits(text).unwrap_err(), want, "{text:?}");
    }
}

#[test]
fn check_of_fixture() {
    let e = parse(FIXTURE).unwrap();
    let l = limits(include_str!("../fixtures/limits.txt"));
    assert_eq!(
        check_report(&e, &l, "2026-03"),
        "food over by 54.20 (spent 254.20 of 200.00)\n"
    );
    assert_eq!(check_report(&e, &l, "2026-04"), "within limits\n");
    assert_eq!(check_report(&e, &l, "2026-05"), "within limits\n");
}

#[test]
fn check_ordering_and_rules() {
    let e = parse(
        "2026-01-01 -15.00 b\n2026-01-02 -15.00 a\n2026-01-03 -30.00 c\n2026-01-04 -9.00 d\n\
         2026-01-05 -10.00 e\n2026-01-06 +500.00 e\n2026-01-07 -5.00 nolimit\n2026-02-01 -99.00 b\n",
    )
    .unwrap();
    let l = limits("a 10.00\nb 10.00\nc 10.00\nd 9.00\ne 10.00\nf 1.00");
    // c is over by 20.00; a and b by 5.00 (tie by name); d and e are exactly at the limit;
    // income does not count; February spending does not count in January.
    assert_eq!(
        check_report(&e, &l, "2026-01"),
        "c over by 20.00 (spent 30.00 of 10.00)\n\
         a over by 5.00 (spent 15.00 of 10.00)\n\
         b over by 5.00 (spent 15.00 of 10.00)\n"
    );
    assert_eq!(check_report(&e, &l, "2026-02"), "b over by 89.00 (spent 99.00 of 10.00)\n");
}

#[test]
fn run_check() {
    let read = |name: &str| match name {
        "f" => Some("2026-03-01 -5.00 a\n".to_string()),
        "badf" => Some("2026-03-01 -5.00 A\n".to_string()),
        "l" => Some("a 1.00\n".to_string()),
        "badl" => Some("a\n".to_string()),
        _ => None,
    };
    let go = |a: &[&str]| run(&args(a), read);
    assert_eq!(go(&["check", "f", "l", "2026-03"]).unwrap(), "a over by 4.00 (spent 5.00 of 1.00)\n");
    assert_eq!(go(&["check", "f", "l", "2026-04"]).unwrap(), "within limits\n");
    // files are read and checked in the order they are named
    assert_eq!(go(&["check", "nof", "nol", "2026-03"]).unwrap_err(), "cannot read nof");
    assert_eq!(go(&["check", "badf", "nol", "2026-03"]).unwrap_err(), "line 1: bad category");
    assert_eq!(go(&["check", "f", "nol", "2026-03"]).unwrap_err(), "cannot read nol");
    assert_eq!(go(&["check", "badf", "badl", "2026-03"]).unwrap_err(), "line 1: bad category");
    assert_eq!(go(&["check", "f", "badl", "2026-03"]).unwrap_err(), "limits line 1: expected CATEGORY AMOUNT");
    // arguments are checked first
    for bad in [&["check", "f", "l"][..], &["check", "f", "l", "2026-13"], &["check", "nof", "nol", "x"], &["check", "f", "l", "2026-03", "x"], &["check"]] {
        assert_eq!(go(bad).unwrap_err(), USAGE, "{bad:?}");
    }
    assert_eq!(
        USAGE,
        "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM"
    );
}
