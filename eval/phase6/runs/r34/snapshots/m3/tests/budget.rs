use budget::*;
use std::process::Command;

fn bin(args: &[&str]) -> (String, String, Option<i32>) {
    let o = Command::new(env!("CARGO_BIN_EXE_budget")).args(args).output().unwrap();
    (
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
        o.status.code(),
    )
}

fn fixture() -> String {
    format!("{}/fixtures/budget.txt", env!("CARGO_MANIFEST_DIR"))
}

fn row(name: &str, amt: &str) -> String {
    format!("{name:<20} {amt:>10}\n")
}

fn err(text: &str) -> String {
    parse_budget(text).unwrap_err().to_string()
}

#[test]
fn dates() {
    assert_eq!(parse_date("2026-03-01"), Some((2026, 3, 1)));
    assert_eq!(parse_date("2024-02-29"), Some((2024, 2, 29)));
    assert_eq!(parse_date("2100-02-28"), None);
    assert_eq!(parse_date("2026-02-29"), None);
    assert_eq!(parse_date("2000-02-29"), Some((2000, 2, 29)));
    assert_eq!(parse_date("1999-12-31"), None);
    assert_eq!(parse_date("2100-01-01"), None);
    assert_eq!(parse_date("2026-04-31"), None);
    assert_eq!(parse_date("2026-13-01"), None);
    assert_eq!(parse_date("2026-00-10"), None);
    assert_eq!(parse_date("2026-01-00"), None);
    assert_eq!(parse_date("2026-1-01"), None);
    assert_eq!(parse_date("2026-01-+1"), None);
    assert_eq!(parse_date("2026/01/01"), None);
    assert_eq!(parse_date("é026-01-01"), None);
}

#[test]
fn amounts() {
    assert_eq!(parse_amount("+2500.00"), Some(250000));
    assert_eq!(parse_amount("-54.20"), Some(-5420));
    assert_eq!(parse_amount("0.01"), Some(1));
    assert_eq!(parse_amount("9999999.99"), Some(999999999));
    assert_eq!(parse_amount("-9999999.99"), Some(-999999999));
    for bad in [
        "", "+", "0.00", "+0.00", "-0.00", "12", "12.5", "12.345", ".50", "1.", "10000000.00",
        "++1.00", "+-1.00", "1,00", "1.0a", "+ 1.00", "1.-5", "-+1.00",
    ] {
        assert_eq!(parse_amount(bad), None, "{bad}");
    }
}

#[test]
fn categories() {
    assert!(valid_category("a"));
    assert!(valid_category("food-2"));
    assert!(valid_category("abcdefghij0123456789"));
    assert!(!valid_category(""));
    assert!(!valid_category("abcdefghij01234567890"));
    assert!(!valid_category("Food"));
    assert!(!valid_category("fo_od"));
    assert!(!valid_category("café"));
}

#[test]
fn months() {
    assert_eq!(parse_month("2026-03"), Some((2026, 3)));
    for bad in ["2026-3", "2026-13", "2026-00", "1999-12", "2100-01", "2026-03-01", "", "2026+03", "+026-03"] {
        assert_eq!(parse_month(bad), None, "{bad}");
    }
}

#[test]
fn parse_ok_and_ignored_lines() {
    let text = "# c\n\n   \n  # indented comment\n2026-01-01   +1.50  food  a note\n2026-01-01 -2.00 x\n";
    let e = parse_budget(text).unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!(e[0], Entry { date: (2026, 1, 1), cents: 150, category: "food".into() });
    assert_eq!(e[1].cents, -200);
    assert_eq!(parse_budget("").unwrap(), vec![]);
    // CRLF line endings
    assert_eq!(parse_budget("2026-01-01 -2.00 x\r\n").unwrap().len(), 1);
}

#[test]
fn line_errors() {
    assert_eq!(err("2026-01-01 1.00\n"), "line 1: expected DATE AMOUNT CATEGORY");
    assert_eq!(err("x\n"), "line 1: expected DATE AMOUNT CATEGORY");
    assert_eq!(err("# c\n\n2026-02-30 1.00 a"), "line 3: bad date");
    assert_eq!(err("2026-01-01 1 a"), "line 1: bad amount");
    assert_eq!(err("2026-01-01 1.00 A"), "line 1: bad category");
    assert_eq!(err("2026-01-02 1.00 a\n2026-01-01 1.00 a"), "line 2: out of date order");
    // check order: fewer fields first, then date, amount, category, order
    assert_eq!(err("bad 1.00"), "line 1: expected DATE AMOUNT CATEGORY");
    assert_eq!(err("bad bad BAD"), "line 1: bad date");
    assert_eq!(err("2026-01-01 bad BAD"), "line 1: bad amount");
    assert_eq!(err("2026-01-02 1.00 a\n2026-01-01 1.00 BAD"), "line 2: bad category");
    // first bad line wins
    assert_eq!(err("2026-01-01 1.00 a\nbad\n2026-01-01 x a"), "line 2: expected DATE AMOUNT CATEGORY");
    // a tab is not a separator
    assert_eq!(err("2026-01-01\t1.00\ta"), "line 1: expected DATE AMOUNT CATEGORY");
}

#[test]
fn formatting() {
    assert_eq!(format_cents(0), "0.00");
    assert_eq!(format_cents(5), "0.05");
    assert_eq!(format_cents(-5), "-0.05");
    assert_eq!(format_cents(281030), "2810.30");
    assert_eq!(format_cents(-95000), "-950.00");
}

#[test]
fn summary_cli() {
    let (o, e, c) = bin(&["summary", &fixture()]);
    assert_eq!(o, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n");
    assert_eq!(e, "");
    assert_eq!(c, Some(0));
}

#[test]
fn summary_negative_balance_and_empty() {
    let e = parse_budget("2026-01-01 -5.00 a\n2026-01-02 +1.25 b\n").unwrap();
    assert_eq!(summary(&e), "entries 2\nincome 1.25\nspending 5.00\nbalance -3.75\n");
    assert_eq!(summary(&[]), "entries 0\nincome 0.00\nspending 0.00\nbalance 0.00\n");
}

#[test]
fn month_cli() {
    let (o, e, c) = bin(&["month", "2026-03", &fixture()]);
    assert_eq!(
        o,
        "rent                    -950.00\n\
         food                    -254.20\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1272.80\n"
    );
    // note: sorted lowest first
    assert_eq!(e, "");
    assert_eq!(c, Some(0));
}

#[test]
fn month_empty_and_ties() {
    let (o, _, c) = bin(&["month", "2026-05", &fixture()]);
    assert_eq!(o, row("TOTAL", "0.00"));
    assert_eq!(c, Some(0));
    let e = parse_budget("2026-01-01 -1.00 b\n2026-01-01 -1.00 a\n2026-01-02 +1.00 c\n2026-02-01 -9.00 z\n").unwrap();
    assert_eq!(
        month_report(&e, (2026, 1)),
        [row("a", "-1.00"), row("b", "-1.00"), row("c", "1.00"), row("TOTAL", "-1.00")].concat()
    );
    // a category whose entries cancel out
    let e = parse_budget("2026-01-01 -1.00 a\n2026-01-02 +1.00 a\n").unwrap();
    assert_eq!(month_report(&e, (2026, 1)), [row("a", "0.00"), row("TOTAL", "0.00")].concat());
    // same month in another year is not included
    let e = parse_budget("2026-01-01 -1.00 a\n2027-01-01 -2.00 a\n").unwrap();
    assert_eq!(month_report(&e, (2027, 1)), [row("a", "-2.00"), row("TOTAL", "-2.00")].concat());
}

fn limits_err(text: &str) -> String {
    parse_limits(text).unwrap_err().to_string()
}

#[test]
fn limits_parse() {
    let l = parse_limits("# monthly limits\n\n   \nfood 200.00\n  transport   30.00 \n rent 950.00\n").unwrap();
    assert_eq!(l.len(), 3);
    assert_eq!(l["food"], 20000);
    assert_eq!(l["transport"], 3000);
    assert_eq!(parse_limits("").unwrap().len(), 0);
    assert_eq!(parse_limits("a 0.01\r\n").unwrap()["a"], 1);
}

#[test]
fn limits_errors() {
    assert_eq!(limits_err("food\n"), "line 1: expected CATEGORY AMOUNT");
    assert_eq!(limits_err("# c\nfood 1.00 note\n"), "line 2: expected CATEGORY AMOUNT");
    assert_eq!(limits_err("Food 1.00"), "line 1: bad category");
    assert_eq!(limits_err("food 1"), "line 1: bad amount");
    assert_eq!(limits_err("food 0.00"), "line 1: bad amount");
    assert_eq!(limits_err("food +5.00"), "line 1: bad amount");
    assert_eq!(limits_err("food -5.00"), "line 1: bad amount");
    assert_eq!(limits_err("food 10000000.00"), "line 1: bad amount");
    assert_eq!(limits_err("food 1.00\nrent 2.00\nfood 3.00"), "line 3: duplicate category");
    // order of checks
    assert_eq!(limits_err("BAD"), "line 1: expected CATEGORY AMOUNT");
    assert_eq!(limits_err("BAD x"), "line 1: bad category");
    assert_eq!(limits_err("food 1.00\nfood x"), "line 2: bad amount");
    // first bad line wins
    assert_eq!(limits_err("food 1.00\nfood 2.00\nbad"), "line 2: duplicate category");
}

fn write_tmp(name: &str, text: &str) -> String {
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn check_ordering_and_income() {
    let e = parse_budget(
        "2026-01-01 -15.00 b\n2026-01-02 -15.00 a\n2026-01-03 -30.00 c\n2026-01-04 +500.00 d\n\
         2026-01-05 -5.00 nolimit\n2026-02-01 -99.00 a\n",
    )
    .unwrap();
    let l = parse_limits("a 10.00\nb 10.00\nc 10.00\nd 1.00\ne 1.00\n").unwrap();
    // c exceeds by 20.00; a and b by 5.00 each (a first); d is income only; e has no entries
    assert_eq!(
        check_report(&e, &l, (2026, 1)),
        "c over by 20.00 (spent 30.00 of 10.00)\n\
         a over by 5.00 (spent 15.00 of 10.00)\n\
         b over by 5.00 (spent 15.00 of 10.00)\n"
    );
    // income offsetting spending does not count: only negative amounts are summed
    let e = parse_budget("2026-01-01 -15.00 a\n2026-01-02 +100.00 a\n").unwrap();
    let l = parse_limits("a 10.00\n").unwrap();
    assert_eq!(check_report(&e, &l, (2026, 1)), "a over by 5.00 (spent 15.00 of 10.00)\n");
    // spending equal to the limit is within it
    let e = parse_budget("2026-01-01 -10.00 a\n").unwrap();
    assert_eq!(check_report(&e, &l, (2026, 1)), "within limits\n");
    assert_eq!(check_report(&[], &l, (2026, 1)), "within limits\n");
}

const USAGE: &str =
    "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

fn extra() -> String {
    format!("{}/fixtures/extra.txt", env!("CARGO_MANIFEST_DIR"))
}

fn limits_fixture() -> String {
    format!("{}/fixtures/limits.txt", env!("CARGO_MANIFEST_DIR"))
}

/// Runs the program expecting an error: nothing on stdout, status 1. Returns the message.
fn fails(args: &[&str]) -> String {
    let (o, e, c) = bin(args);
    assert_eq!(o, "", "{args:?}");
    assert_eq!(c, Some(1), "{args:?}");
    let e = e.trim_end();
    assert!(e.starts_with("error: "), "{e}");
    e["error: ".len()..].to_string()
}

#[test]
fn usage_errors() {
    let (f, x, l) = (fixture(), extra(), limits_fixture());
    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec!["bogus", &f],
        vec!["summary"],
        vec!["month"],
        vec!["month", "2026-03"],
        vec!["month", "2026-3", &f],
        vec!["month", "2026-13", &f, &x],
        vec!["month", "1999-01", &f],
        vec!["month", "2100-01", &f],
        // the old argument orders are no longer valid
        vec!["month", &f, "2026-03"],
        vec!["check"],
        vec!["check", &l],
        vec!["check", &l, "2026-03"],
        vec!["check", &l, "2026-13", &f],
        vec!["check", &f, &l, "2026-03"],
        // bad arguments are reported before any file is read
        vec!["month", "2026-13", "no/such"],
        vec!["check", "no/such", "2026-1", "no/such2"],
    ];
    for args in cases {
        assert_eq!(fails(&args), USAGE, "{args:?}");
    }
}

#[test]
fn summary_many_files() {
    let (f, x) = (fixture(), extra());
    let (o, e, c) = bin(&["summary", &f, &x]);
    assert_eq!(o, "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n");
    assert_eq!((e.as_str(), c), ("", Some(0)));
    // the same file twice counts twice; order of files does not matter
    let (o, _, _) = bin(&["summary", &f, &f]);
    assert_eq!(o, "entries 18\nincome 10000.00\nspending 4379.40\nbalance 5620.60\n");
    let (a, _, _) = bin(&["summary", &x, &f]);
    let (b, _, _) = bin(&["summary", &f, &x]);
    assert_eq!(a, b);
}

#[test]
fn month_many_files() {
    let (f, x) = (fixture(), extra());
    let (o, e, c) = bin(&["month", "2026-03", &f, &x]);
    assert_eq!(
        o,
        [
            row("rent", "-950.00"),
            row("food", "-279.30"),
            row("fun", "-40.00"),
            row("transport", "-23.00"),
            row("salary", "2500.00"),
            row("TOTAL", "1207.70"),
        ]
        .concat()
    );
    assert_eq!((e.as_str(), c), ("", Some(0)));
    // a month only the second file has entries in
    let (o, _, _) = bin(&["month", "2026-04", &x]);
    assert_eq!(o, [row("fun", "-80.00"), row("TOTAL", "-80.00")].concat());
    let (o, _, _) = bin(&["month", "2026-04", &f, &x]);
    assert_eq!(
        o,
        [
            row("rent", "-950.00"),
            row("fun", "-80.00"),
            row("transport", "-12.50"),
            row("salary", "2500.00"),
            row("TOTAL", "1457.50"),
        ]
        .concat()
    );
    let (o, _, _) = bin(&["month", "2026-05", &f, &x]);
    assert_eq!(o, row("TOTAL", "0.00"));
}

#[test]
fn files_interleave_but_each_must_be_ordered() {
    let a = write_tmp("budget_test_inter_a.txt", "2026-01-01 -1.00 a\n2026-01-10 -1.00 a\n");
    let b = write_tmp("budget_test_inter_b.txt", "2026-01-05 -2.00 a\n2026-01-06 -2.00 a\n");
    let (o, _, c) = bin(&["month", "2026-01", &a, &b]);
    assert_eq!(o, [row("a", "-6.00"), row("TOTAL", "-6.00")].concat());
    assert_eq!(c, Some(0));
    // the order check restarts at each file
    let late = write_tmp("budget_test_inter_late.txt", "2026-12-31 -1.00 a\n");
    let early = write_tmp("budget_test_inter_early.txt", "2026-01-01 -1.00 a\n");
    let (_, _, c) = bin(&["summary", &late, &early]);
    assert_eq!(c, Some(0));
    for p in [a, b, late, early] {
        std::fs::remove_file(p).ok();
    }
}

#[test]
fn file_errors_name_the_file() {
    let (f, x) = (fixture(), extra());
    let bad = write_tmp("budget_test_m3_bad.txt", "2026-01-01 -1.00 a\n2026-01-01 -1.0 a\n");
    let unordered = write_tmp("budget_test_m3_order.txt", "2026-01-02 -1.00 a\n2026-01-01 -1.00 a\n");
    let worse = write_tmp("budget_test_m3_worse.txt", "x\n");

    assert_eq!(fails(&["summary", &bad]), format!("{bad} line 2: bad amount"));
    assert_eq!(fails(&["summary", &f, &bad, &x]), format!("{bad} line 2: bad amount"));
    assert_eq!(fails(&["month", "2026-01", &f, &x, &unordered]), format!("{unordered} line 2: out of date order"));
    assert_eq!(
        fails(&["summary", &f, &worse]),
        format!("{worse} line 1: expected DATE AMOUNT CATEGORY")
    );
    // the first bad file in command-line order is the one reported
    assert_eq!(fails(&["summary", &worse, &bad]), format!("{worse} line 1: expected DATE AMOUNT CATEGORY"));
    assert_eq!(fails(&["summary", &bad, &worse]), format!("{bad} line 2: bad amount"));
    // a bad file is reported before a later unreadable one, and vice versa
    assert_eq!(fails(&["summary", &bad, "no/such"]), format!("{bad} line 2: bad amount"));
    assert_eq!(fails(&["summary", "no/such", &bad]), "cannot read no/such");
    assert_eq!(fails(&["summary", &f, "no/such/file.txt"]), "cannot read no/such/file.txt");
    assert_eq!(fails(&["month", "2026-03", "no/such"]), "cannot read no/such");
    for p in [bad, unordered, worse] {
        std::fs::remove_file(p).ok();
    }
}

#[test]
fn check_many_files() {
    let (f, x, l) = (fixture(), extra(), limits_fixture());
    let (o, e, c) = bin(&["check", &l, "2026-03", &f]);
    assert_eq!(o, "food over by 54.20 (spent 254.20 of 200.00)\n");
    assert_eq!((e.as_str(), c), ("", Some(0)));
    // extra.txt adds 25.10 of food and 40.00 of fun (limit 50.00) in March
    let (o, _, _) = bin(&["check", &l, "2026-03", &f, &x]);
    assert_eq!(o, "food over by 79.30 (spent 279.30 of 200.00)\n");
    // spending in several files adds up: fun is 80.00 in April against 50.00
    let (o, _, _) = bin(&["check", &l, "2026-04", &f, &x]);
    assert_eq!(o, "fun over by 30.00 (spent 80.00 of 50.00)\n");
    let (o, _, _) = bin(&["check", &l, "2026-04", &f]);
    assert_eq!(o, "within limits\n");
    // two files that only together exceed a limit
    let a = write_tmp("budget_test_chk_a.txt", "2026-01-01 -6.00 fun\n");
    let b = write_tmp("budget_test_chk_b.txt", "2026-01-01 -6.00 fun\n");
    let lim = write_tmp("budget_test_chk_l.txt", "fun 10.00\n");
    let (o, _, _) = bin(&["check", &lim, "2026-01", &a]);
    assert_eq!(o, "within limits\n");
    let (o, _, _) = bin(&["check", &lim, "2026-01", &a, &b]);
    assert_eq!(o, "fun over by 2.00 (spent 12.00 of 10.00)\n");
    for p in [a, b, lim] {
        std::fs::remove_file(p).ok();
    }
}

#[test]
fn check_errors() {
    let f = fixture();
    let badl = write_tmp("budget_test_m3_limits_bad.txt", "food 1.00\nfood 2.00\n");
    let badb = write_tmp("budget_test_m3_check_bad.txt", "2026-01-01 -1.0 a\n");
    // errors in the limits file name it as given
    assert_eq!(fails(&["check", &badl, "2026-03", &f]), format!("{badl} line 2: duplicate category"));
    assert_eq!(fails(&["check", &limits_fixture(), "2026-03", &badb]), format!("{badb} line 1: bad amount"));
    // files are read in the order named: the limits file first
    assert_eq!(fails(&["check", &badl, "2026-03", &badb]), format!("{badl} line 2: duplicate category"));
    assert_eq!(fails(&["check", "no/such", "2026-03", &badb]), "cannot read no/such");
    assert_eq!(fails(&["check", &limits_fixture(), "2026-03", "no/such2", &badb]), "cannot read no/such2");
    assert_eq!(
        fails(&["check", &limits_fixture(), "2026-03", &badb, "no/such2"]),
        format!("{badb} line 1: bad amount")
    );
    for p in [badl, badb] {
        std::fs::remove_file(p).ok();
    }
}
