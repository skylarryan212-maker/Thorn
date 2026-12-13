use budget::amount::{format, parse};

#[test]
fn parses_valid_amounts_to_cents() {
    assert_eq!(parse("2500.00"), Some(250_000));
    assert_eq!(parse("+2500.00"), Some(250_000));
    assert_eq!(parse("-54.20"), Some(-5_420));
    assert_eq!(parse("0.01"), Some(1));
    assert_eq!(parse("-0.01"), Some(-1));
    assert_eq!(parse("007.50"), Some(750));
    assert_eq!(parse("1234567.89"), Some(123_456_789));
    assert_eq!(parse("-9999999.99"), Some(-999_999_999));
}

#[test]
fn rejects_malformed_amounts() {
    let bad = [
        "",
        "+",
        "-",
        ".",
        "+.50",
        "-.50",
        "5",
        "0.5",
        "0.500",
        "1.2",
        "1.234",
        "12345678.00",
        "0.00",
        "+0.00",
        "-0.00",
        "1,00",
        "1.00.0",
        "--1.00",
        "+-1.00",
        " 1.00",
        "1.00 ",
        "1.0a",
        "5.",
        "1e2",
    ];
    for field in bad {
        assert_eq!(parse(field), None, "{field:?} should be rejected");
    }
}

#[test]
fn formats_cents_as_amounts() {
    assert_eq!(format(0), "0.00");
    assert_eq!(format(5), "0.05");
    assert_eq!(format(100), "1.00");
    assert_eq!(format(250_000), "2500.00");
    assert_eq!(format(123_456_789), "1234567.89");
    assert_eq!(format(-1), "-0.01");
    assert_eq!(format(-100), "-1.00");
    assert_eq!(format(-5_420), "-54.20");
}
