use budget::limits::{parse, Limit};

const FIXTURE: &str = include_str!("../fixtures/limits.txt");

fn error(text: &str) -> String {
    parse(text).expect_err("expected a parse error")
}

fn limit(category: &str, cents: i64) -> Limit {
    Limit {
        category: category.to_string(),
        cents,
    }
}

#[test]
fn fixture_has_four_limits_in_order() {
    let limits = parse(FIXTURE).unwrap();
    assert_eq!(
        limits,
        vec![
            limit("food", 20_000),
            limit("transport", 3_000),
            limit("rent", 95_000),
            limit("fun", 5_000),
        ]
    );
}

#[test]
fn blank_comment_and_space_only_lines_are_skipped() {
    let text = "# header\n\n   \n  # indented\n#food 1.00\nfood 1.00\n";
    assert_eq!(parse(text).unwrap(), vec![limit("food", 100)]);
}

#[test]
fn fields_may_be_separated_by_several_spaces() {
    assert_eq!(
        parse("food    12.34  \n").unwrap(),
        vec![limit("food", 1_234)]
    );
}

#[test]
fn crlf_and_missing_final_newline_are_accepted() {
    let limits = parse("food 1.00\r\nrent 2.00").unwrap();
    assert_eq!(limits, vec![limit("food", 100), limit("rent", 200)]);
}

#[test]
fn empty_limits_file_is_valid() {
    assert_eq!(parse("# none\n").unwrap(), vec![]);
    assert_eq!(parse("").unwrap(), vec![]);
}

#[test]
fn line_without_exactly_two_fields_is_reported() {
    assert_eq!(error("food\n"), "limits line 1: expected CATEGORY AMOUNT");
    assert_eq!(
        error("food 1.00 extra\n"),
        "limits line 1: expected CATEGORY AMOUNT"
    );
    assert_eq!(
        error("food 1.00 with a note\n"),
        "limits line 1: expected CATEGORY AMOUNT"
    );
    assert_eq!(
        error("2026-03-01 -5.00 food\n"),
        "limits line 1: expected CATEGORY AMOUNT"
    );
}

#[test]
fn bad_categories_are_reported() {
    for category in ["Food", "food_x", "food.x", "é", "abcdefghijklmnopqrstu"] {
        assert_eq!(
            error(&format!("{category} 1.00\n")),
            "limits line 1: bad category",
            "{category} should be a bad category"
        );
    }
}

#[test]
fn bad_amounts_are_reported() {
    let bad = [
        "+5.00",
        "-5.00",
        "0.00",
        "5",
        "0.5",
        "1.234",
        "12345678.00",
        "5.",
        "x",
        "1,00",
    ];
    for amount in bad {
        assert_eq!(
            error(&format!("food {amount}\n")),
            "limits line 1: bad amount",
            "{amount} should be a bad amount"
        );
    }
}

#[test]
fn amount_limits_are_inclusive() {
    assert_eq!(
        parse("food 9999999.99\n").unwrap(),
        vec![limit("food", 999_999_999)]
    );
    assert_eq!(parse("food 0.01\n").unwrap(), vec![limit("food", 1)]);
    assert!(parse("abcdefghijklmnopqrst 1.00\n").is_ok());
}

#[test]
fn duplicate_category_is_reported() {
    assert_eq!(
        error("food 1.00\nrent 2.00\nfood 3.00\n"),
        "limits line 3: duplicate category"
    );
}

#[test]
fn checks_run_in_order_expected_category_amount_duplicate() {
    // Category is checked before the amount, and the amount before duplicates.
    assert_eq!(error("Food 0.00\n"), "limits line 1: bad category");
    assert_eq!(
        error("food +1.00\nfood 1.00\n"),
        "limits line 1: bad amount"
    );
    assert_eq!(error("food 1.00\nfood 0.00\n"), "limits line 2: bad amount");
    assert_eq!(
        error("food 1.00\nfood\n"),
        "limits line 2: expected CATEGORY AMOUNT"
    );
    assert_eq!(
        error("food 1.00\nFood 1.00\n"),
        "limits line 2: bad category"
    );
}

#[test]
fn line_numbers_count_comments_and_blank_lines() {
    assert_eq!(
        error("# header\n\nfood 1.00\nbogus\n"),
        "limits line 4: expected CATEGORY AMOUNT"
    );
}
