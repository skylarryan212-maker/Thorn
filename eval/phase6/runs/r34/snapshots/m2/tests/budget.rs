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
    let (o, e, c) = bin(&["month", &fixture(), "2026-03"]);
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
    let (o, _, c) = bin(&["month", &fixture(), "2026-05"]);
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

#[test]
fn errors_cli() {
    let usage = "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM";
    let f = fixture();
    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec!["summary"],
        vec!["summary", &f, "extra"],
        vec!["month", &f],
        vec!["month", &f, "2026-3"],
        vec!["month", &f, "2026-13"],
        vec!["month", &f, "1999-01"],
        vec!["month", &f, "2026-01", "x"],
        vec!["bogus", &f],
    ];
    for args in cases {
        let (o, e, c) = bin(&args);
        assert_eq!(o, "", "{args:?}");
        assert!(e.trim_end().ends_with(usage), "{args:?}: {e}");
        assert_eq!(c, Some(1), "{args:?}");
    }
    let (o, e, c) = bin(&["summary", "no/such/file.txt"]);
    assert_eq!((o.as_str(), c), ("", Some(1)));
    assert!(e.trim_end().ends_with("cannot read no/such/file.txt"), "{e}");
}

#[test]
fn bad_file_cli() {
    let path = std::env::temp_dir().join("budget_test_bad.txt");
    std::fs::write(&path, "2026-01-01 -1.00 a\n2026-01-01 -1.0 a\n").unwrap();
    let p = path.to_str().unwrap();
    for args in [vec!["summary", p], vec!["month", p, "2026-01"]] {
        let (o, e, c) = bin(&args);
        assert_eq!(o, "");
        assert_eq!(e.trim_end(), "error: line 2: bad amount");
        assert_eq!(c, Some(1));
    }
    std::fs::remove_file(&path).ok();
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
    assert_eq!(limits_err("food\n"), "limits line 1: expected CATEGORY AMOUNT");
    assert_eq!(limits_err("# c\nfood 1.00 note\n"), "limits line 2: expected CATEGORY AMOUNT");
    assert_eq!(limits_err("Food 1.00"), "limits line 1: bad category");
    assert_eq!(limits_err("food 1"), "limits line 1: bad amount");
    assert_eq!(limits_err("food 0.00"), "limits line 1: bad amount");
    assert_eq!(limits_err("food +5.00"), "limits line 1: bad amount");
    assert_eq!(limits_err("food -5.00"), "limits line 1: bad amount");
    assert_eq!(limits_err("food 10000000.00"), "limits line 1: bad amount");
    assert_eq!(limits_err("food 1.00\nrent 2.00\nfood 3.00"), "limits line 3: duplicate category");
    // order of checks
    assert_eq!(limits_err("BAD"), "limits line 1: expected CATEGORY AMOUNT");
    assert_eq!(limits_err("BAD x"), "limits line 1: bad category");
    assert_eq!(limits_err("food 1.00\nfood x"), "limits line 2: bad amount");
    // first bad line wins
    assert_eq!(limits_err("food 1.00\nfood 2.00\nbad"), "limits line 2: duplicate category");
}

fn write_tmp(name: &str, text: &str) -> String {
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn check_cli_over() {
    let l = write_tmp(
        "budget_test_limits1.txt",
        "# monthly limits\nfood 200.00\ntransport 30.00\nrent 950.00\nfun 50.00\n",
    );
    let (o, e, c) = bin(&["check", &fixture(), &l, "2026-03"]);
    assert_eq!(o, "food over by 54.20 (spent 254.20 of 200.00)\n");
    assert_eq!(e, "");
    assert_eq!(c, Some(0));
    // April: nothing over (food has no entries, rent is exactly at its limit)
    let (o, _, c) = bin(&["check", &fixture(), &l, "2026-04"]);
    assert_eq!(o, "within limits\n");
    assert_eq!(c, Some(0));
    std::fs::remove_file(&l).ok();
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

#[test]
fn check_cli_errors() {
    let f = fixture();
    let good = write_tmp("budget_test_limits_good.txt", "food 1.00\n");
    let badl = write_tmp("budget_test_limits_bad.txt", "food 1.00\nfood 2.00\n");
    let badb = write_tmp("budget_test_check_badbudget.txt", "2026-01-01 -1.0 a\n");

    // usage: wrong argument counts and bad month, even when files are bad
    for args in [
        vec!["check"],
        vec!["check", &f],
        vec!["check", &f, &good],
        vec!["check", &f, &good, "2026-13"],
        vec!["check", "no/such", "no/such2", "2026-1"],
        vec!["check", &f, &good, "2026-03", "x"],
    ] {
        let (o, e, c) = bin(&args);
        assert_eq!(o, "");
        assert!(
            e.trim_end().ends_with(
                "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM"
            ),
            "{args:?}: {e}"
        );
        assert_eq!(c, Some(1));
    }

    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["check", "no/such", &good, "2026-03"], "cannot read no/such"),
        (vec!["check", &f, "no/such.txt", "2026-03"], "cannot read no/such.txt"),
        // files are read in the order named: budget file first
        (vec!["check", "no/such", "no/such2", "2026-03"], "cannot read no/such"),
        (vec!["check", &badb, &badl, "2026-03"], "line 1: bad amount"),
        (vec!["check", &f, &badl, "2026-03"], "limits line 2: duplicate category"),
    ];
    for (args, msg) in cases {
        let (o, e, c) = bin(&args);
        assert_eq!(o, "", "{args:?}");
        assert!(e.starts_with("error: "), "{e}");
        assert_eq!(e.trim_end().trim_start_matches("error: "), msg, "{args:?}");
        assert_eq!(c, Some(1));
    }
    for p in [good, badl, badb] {
        std::fs::remove_file(p).ok();
    }
}

#[test]
fn check_cli_fixture() {
    let l = format!("{}/fixtures/limits.txt", env!("CARGO_MANIFEST_DIR"));
    let (o, _, c) = bin(&["check", &fixture(), &l, "2026-03"]);
    assert_eq!(o, "food over by 54.20 (spent 254.20 of 200.00)\n");
    assert_eq!(c, Some(0));
}
