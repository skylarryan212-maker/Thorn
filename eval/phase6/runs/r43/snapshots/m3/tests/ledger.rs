use budget::ledger::{parse, parse_date, parse_month, Date, Entry};

const FIXTURE: &str = include_str!("../fixtures/budget.txt");

fn error(text: &str) -> String {
    parse(text).expect_err("expected a parse error").to_string()
}

fn entry(year: u32, month: u32, day: u32, cents: i64, category: &str) -> Entry {
    Entry {
        date: Date { year, month, day },
        cents,
        category: category.to_string(),
    }
}

#[test]
fn fixture_has_nine_entries_in_order() {
    let entries = parse(FIXTURE).unwrap();
    assert_eq!(entries.len(), 9);
    assert_eq!(entries[0], entry(2026, 3, 1, 250_000, "salary"));
    assert_eq!(entries[2], entry(2026, 3, 2, -5_420, "food"));
    assert_eq!(entries[8], entry(2026, 4, 3, -1_250, "transport"));
}

#[test]
fn note_after_category_is_ignored() {
    let entries = parse("2026-03-01 -5.00 food 2026-99-99 0.00 ZZZ # more\n").unwrap();
    assert_eq!(entries, vec![entry(2026, 3, 1, -500, "food")]);
}

#[test]
fn blank_comment_and_space_only_lines_are_skipped() {
    let text = "# header\n\n   \n  # indented comment\n#2026-03-01 -5.00 food\n\
                2026-03-01 -5.00 food\n";
    let entries = parse(text).unwrap();
    assert_eq!(entries, vec![entry(2026, 3, 1, -500, "food")]);
}

#[test]
fn fields_may_be_separated_by_several_spaces() {
    let entries = parse("2026-03-01    -5.00   food    lunch\n").unwrap();
    assert_eq!(entries, vec![entry(2026, 3, 1, -500, "food")]);
}

#[test]
fn equal_dates_are_allowed() {
    let entries = parse("2026-03-01 -5.00 food\n2026-03-01 +1.00 salary\n").unwrap();
    assert_eq!(entries.len(), 2);
}

#[test]
fn crlf_line_endings_are_accepted() {
    let entries = parse("2026-03-01 -5.00 food\r\n2026-03-02 +1.00 pay\r\n").unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].category, "pay");
}

#[test]
fn line_without_final_newline_is_read() {
    assert_eq!(parse("2026-03-01 -5.00 food").unwrap().len(), 1);
}

#[test]
fn too_few_fields_is_reported() {
    assert_eq!(
        error("2026-03-01 -5.00\n"),
        "line 1: expected DATE AMOUNT CATEGORY"
    );
    assert_eq!(
        error("2026-03-01\n"),
        "line 1: expected DATE AMOUNT CATEGORY"
    );
    assert_eq!(
        error("2026-03-01 bad\n"),
        "line 1: expected DATE AMOUNT CATEGORY"
    );
}

#[test]
fn bad_dates_are_reported() {
    let bad = [
        "2026-02-29",
        "2026-02-30",
        "2026-04-31",
        "2026-13-01",
        "2026-00-10",
        "2026-01-00",
        "2099-02-29",
        "2100-01-01",
        "1999-12-31",
        "2026-3-01",
        "2026-03-1",
        "2026/03/01",
        "20260301",
        "2026-03-0x",
        "26-03-01",
    ];
    for date in bad {
        assert_eq!(
            error(&format!("{date} -5.00 food\n")),
            "line 1: bad date",
            "{date} should be a bad date"
        );
    }
}

#[test]
fn bad_amounts_are_reported() {
    for amount in ["5", "0.5", "+0.00", "-0.00", "12345678.00", "1.2", "x"] {
        assert_eq!(
            error(&format!("2026-03-01 {amount} food\n")),
            "line 1: bad amount",
            "{amount} should be a bad amount"
        );
    }
}

#[test]
fn bad_categories_are_reported() {
    let twenty_one = "abcdefghijklmnopqrstu";
    for category in ["Food", "food_x", "food.x", "é", twenty_one] {
        assert_eq!(
            error(&format!("2026-03-01 -5.00 {category}\n")),
            "line 1: bad category",
            "{category} should be a bad category"
        );
    }
}

#[test]
fn category_length_limits_are_inclusive() {
    let twenty = "abcdefghijklmnopqrst";
    assert!(parse(&format!("2026-03-01 -5.00 {twenty}\n")).is_ok());
    assert!(parse("2026-03-01 -5.00 -\n").is_ok());
    assert!(parse("2026-03-01 -5.00 food-2\n").is_ok());
    assert!(parse("2026-03-01 -5.00 0123\n").is_ok());
}

#[test]
fn out_of_date_order_is_reported() {
    let text = "2026-03-01 -5.00 food\n2026-03-01 -5.00 food\n2026-02-28 -1.00 food\n";
    assert_eq!(error(text), "line 3: out of date order");
}

#[test]
fn line_numbers_count_comments_and_blank_lines() {
    let text = "# header\n\n2026-03-01 -5.00 food\nbogus line here\n";
    assert_eq!(error(text), "line 4: bad date");
}

#[test]
fn first_bad_line_is_the_one_reported() {
    let text = "2026-03-01 -5.00 food\n2026-13-01 -1.00 x\n2026-13-02 5 y\n";
    assert_eq!(error(text), "line 2: bad date");
}

#[test]
fn checks_run_in_order_date_amount_category_order() {
    assert_eq!(error("2026-13-01 0.00 Food\n"), "line 1: bad date");
    assert_eq!(error("2026-03-01 0.00 Food\n"), "line 1: bad amount");
    assert_eq!(error("2026-03-01 1.00 Food\n"), "line 1: bad category");
    // Category is checked before the order, so a bad category on an
    // out-of-order line is reported as a category problem.
    assert_eq!(
        error("2026-03-05 1.00 food\n2026-03-01 1.00 Food\n"),
        "line 2: bad category"
    );
    assert_eq!(
        error("2026-03-05 1.00 food\n2026-03-01 1.00 food\n"),
        "line 2: out of date order"
    );
    // A short line is reported as short, even if its date is out of order.
    assert_eq!(
        error("2026-03-05 1.00 food\n2026-03-01 1.00\n"),
        "line 2: expected DATE AMOUNT CATEGORY"
    );
}

#[test]
fn parse_date_checks_leap_years_and_ranges() {
    assert_eq!(
        parse_date("2024-02-29"),
        Some(Date {
            year: 2024,
            month: 2,
            day: 29
        })
    );
    assert_eq!(
        parse_date("2000-02-29"),
        Some(Date {
            year: 2000,
            month: 2,
            day: 29
        })
    );
    assert_eq!(
        parse_date("2026-04-30"),
        Some(Date {
            year: 2026,
            month: 4,
            day: 30
        })
    );
    assert_eq!(
        parse_date("2099-12-31"),
        Some(Date {
            year: 2099,
            month: 12,
            day: 31
        })
    );
    assert_eq!(parse_date("2026-02-29"), None);
    assert_eq!(parse_date("2026-04-31"), None);
    assert_eq!(parse_date("1999-01-01"), None);
    assert_eq!(parse_date("2100-01-01"), None);
    assert_eq!(parse_date("２026-03-01"), None);
}

#[test]
fn parse_month_accepts_only_yyyy_mm_in_range() {
    assert_eq!(parse_month("2026-03"), Some((2026, 3)));
    assert_eq!(parse_month("2000-01"), Some((2000, 1)));
    assert_eq!(parse_month("2099-12"), Some((2099, 12)));
    for bad in [
        "2026-3",
        "2026-00",
        "2026-13",
        "1999-12",
        "2100-01",
        "2026/03",
        "202603",
        "2026-03-01",
        "",
    ] {
        assert_eq!(parse_month(bad), None, "{bad:?} should be rejected");
    }
}
