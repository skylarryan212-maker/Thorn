//! Reading budget files: each line is `DATE AMOUNT CATEGORY [NOTE]`.

use std::fmt;

/// A calendar date from 2000-01-01 to 2099-12-31.
///
/// The fields are declared year first, so the derived ordering is date order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

/// One budget entry. The note is not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub date: Date,
    /// Amount in cents: negative is spending, positive is income. Never zero.
    pub cents: i64,
    pub category: String,
}

/// A line that breaks the file format, with its 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub problem: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for ParseError {}

/// Parses the text of a budget file.
///
/// Blank lines, lines of only spaces and lines whose first field starts with
/// `#` are skipped. Every other line must be a valid entry, and entries must
/// be in date order. The first bad line is the one reported.
pub fn parse(text: &str) -> Result<Vec<Entry>, ParseError> {
    // Files saved by some Windows editors start with a UTF-8 byte order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut entries: Vec<Entry> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let fields = fields_of(line);
        if is_ignored(&fields) {
            continue;
        }
        let fail = |problem| ParseError {
            line: number,
            problem,
        };
        let entry = parse_fields(&fields).map_err(fail)?;
        if let Some(previous) = entries.last() {
            if entry.date < previous.date {
                return Err(fail("out of date order"));
            }
        }
        entries.push(entry);
    }
    Ok(entries)
}

/// The fields of a line: runs of spaces separate them.
pub fn fields_of(line: &str) -> Vec<&str> {
    line.split(' ').filter(|f| !f.is_empty()).collect()
}

/// Whether a line's fields mean the line is skipped: no fields at all (a blank
/// line or a line of spaces), or a first field that starts with `#`.
pub fn is_ignored(fields: &[&str]) -> bool {
    fields.is_empty() || fields[0].starts_with('#')
}

/// Checks the three required fields of one entry, in the order the format
/// reports problems.
fn parse_fields(fields: &[&str]) -> Result<Entry, &'static str> {
    if fields.len() < 3 {
        return Err("expected DATE AMOUNT CATEGORY");
    }
    let date = parse_date(fields[0]).ok_or("bad date")?;
    let cents = parse_amount(fields[1]).ok_or("bad amount")?;
    if !is_category(fields[2]) {
        return Err("bad category");
    }
    Ok(Entry {
        date,
        cents,
        category: fields[2].to_string(),
    })
}

/// Parses `YYYY-MM-DD`. The date must exist and the year must be 2000 to 2099.
pub fn parse_date(s: &str) -> Option<Date> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let year = digits_value(&b[0..4])?;
    let month = digits_value(&b[5..7])?;
    let day = digits_value(&b[8..10])?;
    if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if day < 1 || day > days_in_month(year, month) {
        return None;
    }
    Some(Date {
        year: year as u16,
        month: month as u8,
        day: day as u8,
    })
}

/// Parses `YYYY-MM` for the `month` command. Year 2000 to 2099, month 01 to 12.
pub fn parse_year_month(s: &str) -> Option<(u16, u8)> {
    let b = s.as_bytes();
    if b.len() != 7 || b[4] != b'-' {
        return None;
    }
    let year = digits_value(&b[0..4])?;
    let month = digits_value(&b[5..7])?;
    if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    Some((year as u16, month as u8))
}

/// Parses an amount into cents: an optional `+` or `-`, 1 to 7 digits, a point,
/// exactly two digits. Zero is rejected.
pub fn parse_amount(s: &str) -> Option<i64> {
    let (negative, unsigned) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let value = parse_magnitude(unsigned)?;
    Some(if negative { -value } else { value })
}

/// Parses an unsigned amount into cents: 1 to 7 digits, a point, exactly two
/// digits. Zero is rejected, and so is any sign.
pub fn parse_magnitude(s: &str) -> Option<i64> {
    let (whole, frac) = s.split_once('.')?;
    if whole.is_empty() || whole.len() > 7 || !all_digits(whole.as_bytes()) {
        return None;
    }
    if frac.len() != 2 || !all_digits(frac.as_bytes()) {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    let frac: i64 = frac.parse().ok()?;
    let value = whole * 100 + frac;
    if value == 0 {
        return None;
    }
    Some(value)
}

/// A category is 1 to 20 characters, each a lowercase ASCII letter, a digit or `-`.
pub fn is_category(s: &str) -> bool {
    (1..=20).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn all_digits(b: &[u8]) -> bool {
    !b.is_empty() && b.iter().all(u8::is_ascii_digit)
}

/// The number written in ASCII digits, or `None` if any byte is not a digit.
fn digits_value(b: &[u8]) -> Option<u32> {
    if !all_digits(b) {
        return None;
    }
    Some(b.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0')))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            let leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if leap {
                29
            } else {
                28
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: u16, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    #[test]
    fn dates_that_exist_are_accepted() {
        assert_eq!(parse_date("2026-03-01"), Some(date(2026, 3, 1)));
        assert_eq!(parse_date("2000-01-01"), Some(date(2000, 1, 1)));
        assert_eq!(parse_date("2099-12-31"), Some(date(2099, 12, 31)));
        assert_eq!(parse_date("2000-02-29"), Some(date(2000, 2, 29)));
        assert_eq!(parse_date("2024-02-29"), Some(date(2024, 2, 29)));
    }

    #[test]
    fn dates_that_do_not_exist_or_are_out_of_range_are_rejected() {
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_date("2100-02-28"), None);
        assert_eq!(parse_date("1999-12-31"), None);
        assert_eq!(parse_date("2026-04-31"), None);
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date("2026-00-10"), None);
        assert_eq!(parse_date("2026-03-00"), None);
        assert_eq!(parse_date("2026-03-32"), None);
    }

    #[test]
    fn malformed_dates_are_rejected() {
        assert_eq!(parse_date("2026-3-01"), None);
        assert_eq!(parse_date("2026/03/01"), None);
        assert_eq!(parse_date("20260301"), None);
        assert_eq!(parse_date("2026-03-1"), None);
        assert_eq!(parse_date("2026-03-011"), None);
        assert_eq!(parse_date("+026-03-01"), None);
        assert_eq!(parse_date("2026-0a-01"), None);
        assert_eq!(parse_date(""), None);
    }

    #[test]
    fn year_month_argument() {
        assert_eq!(parse_year_month("2026-03"), Some((2026, 3)));
        assert_eq!(parse_year_month("2000-01"), Some((2000, 1)));
        assert_eq!(parse_year_month("2099-12"), Some((2099, 12)));
        assert_eq!(parse_year_month("2026-00"), None);
        assert_eq!(parse_year_month("2026-13"), None);
        assert_eq!(parse_year_month("2100-01"), None);
        assert_eq!(parse_year_month("1999-01"), None);
        assert_eq!(parse_year_month("2026-3"), None);
        assert_eq!(parse_year_month("2026_03"), None);
        assert_eq!(parse_year_month("2026-03-01"), None);
        assert_eq!(parse_year_month(""), None);
    }

    #[test]
    fn amounts_are_parsed_into_cents() {
        assert_eq!(parse_amount("+2500.00"), Some(250_000));
        assert_eq!(parse_amount("2500.00"), Some(250_000));
        assert_eq!(parse_amount("-54.20"), Some(-5420));
        assert_eq!(parse_amount("-0.01"), Some(-1));
        assert_eq!(parse_amount("0.01"), Some(1));
        assert_eq!(parse_amount("9999999.99"), Some(999_999_999));
        assert_eq!(parse_amount("-9999999.99"), Some(-999_999_999));
    }

    #[test]
    fn bad_amounts_are_rejected() {
        assert_eq!(parse_amount("0.00"), None);
        assert_eq!(parse_amount("-0.00"), None);
        assert_eq!(parse_amount("+0.00"), None);
        assert_eq!(parse_amount("12345678.00"), None); // 8 digits
        assert_eq!(parse_amount("00000001.00"), None); // 8 digits, even though value is 1
        assert_eq!(parse_amount(".50"), None);
        assert_eq!(parse_amount("-.50"), None);
        assert_eq!(parse_amount("5"), None);
        assert_eq!(parse_amount("5.5"), None);
        assert_eq!(parse_amount("5.555"), None);
        assert_eq!(parse_amount("5."), None);
        assert_eq!(parse_amount("5.0.0"), None);
        assert_eq!(parse_amount("1,50"), None);
        assert_eq!(parse_amount("+-5.00"), None);
        assert_eq!(parse_amount("--5.00"), None);
        assert_eq!(parse_amount("+"), None);
        assert_eq!(parse_amount("-"), None);
        assert_eq!(parse_amount("abc"), None);
        assert_eq!(parse_amount(""), None);
    }

    #[test]
    fn categories() {
        assert!(is_category("food"));
        assert!(is_category("a"));
        assert!(is_category("car-tax-2026"));
        assert!(is_category(&"a".repeat(20)));
        assert!(!is_category(""));
        assert!(!is_category(&"a".repeat(21)));
        assert!(!is_category("Food"));
        assert!(!is_category("food_bills"));
        assert!(!is_category("food!"));
        assert!(!is_category("caf\u{e9}"));
    }

    #[test]
    fn parses_fields_notes_blank_and_comment_lines() {
        let text = "\
# March 2026

2026-03-01 +2500.00 salary March pay

2026-03-02    -54.20   food weekly shop
   # indented comment
2026-03-02 -1.00 food   # not a comment, a note
";
        let entries = parse(text).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].category, "salary");
        assert_eq!(entries[0].cents, 250_000);
        assert_eq!(entries[1].category, "food");
        assert_eq!(entries[1].cents, -5420);
        assert_eq!(entries[2].cents, -100);
    }

    #[test]
    fn a_tab_is_not_a_separator() {
        let err = parse("2026-03-01\t+2500.00 salary\n").unwrap_err();
        assert_eq!(err.problem, "expected DATE AMOUNT CATEGORY");
    }

    #[test]
    fn crlf_line_endings_and_missing_final_newline() {
        let entries = parse("2026-03-01 -1.00 food\r\n2026-03-02 -2.00 food").unwrap();
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn byte_order_mark_is_ignored() {
        let entries = parse("\u{feff}2026-03-01 -1.00 food\n").unwrap();
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn empty_file_has_no_entries() {
        assert_eq!(parse("").unwrap(), Vec::new());
        assert_eq!(parse("# only a comment\n\n").unwrap(), Vec::new());
    }

    #[test]
    fn entries_sharing_a_date_are_allowed() {
        let entries = parse("2026-03-01 -1.00 food\n2026-03-01 -2.00 rent\n").unwrap();
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn errors_report_line_numbers_and_problems() {
        let cases: &[(&str, usize, &str)] = &[
            ("2026-03-01 -1.00\n", 1, "expected DATE AMOUNT CATEGORY"),
            ("\n\n2026-03-01\n", 3, "expected DATE AMOUNT CATEGORY"),
            ("2026-02-30 -1.00 food\n", 1, "bad date"),
            (
                "2026-03-01 -1.00 food\n2026-03-01 1 food\n",
                2,
                "bad amount",
            ),
            ("2026-03-01 -1.00 Food\n", 1, "bad category"),
            (
                "2026-03-01 -1.00 food\n2026-02-28 -1.00 food\n",
                2,
                "out of date order",
            ),
        ];
        for (text, line, problem) in cases {
            let err = parse(text).unwrap_err();
            assert_eq!(
                err,
                ParseError {
                    line: *line,
                    problem
                },
                "input {text:?}"
            );
            assert_eq!(err.to_string(), format!("line {line}: {problem}"));
        }
    }

    #[test]
    fn problems_are_checked_in_order() {
        // Bad date and bad amount and bad category: date wins.
        let err = parse("2026-13-01 0.00 Food\n").unwrap_err();
        assert_eq!(err.problem, "bad date");
        // Bad amount and bad category: amount wins.
        let err = parse("2026-03-01 0.00 Food\n").unwrap_err();
        assert_eq!(err.problem, "bad amount");
        // Out of order is only checked once the line itself is valid.
        let err = parse("2026-03-05 -1.00 food\n2026-03-01 0.00 food\n").unwrap_err();
        assert_eq!(err.problem, "bad amount");
    }

    #[test]
    fn first_bad_line_is_reported() {
        let err = parse("2026-03-05 -1.00 food\nbad\n2026-03-01 x\n").unwrap_err();
        assert_eq!(
            err,
            ParseError {
                line: 2,
                problem: "expected DATE AMOUNT CATEGORY"
            }
        );
    }

    #[test]
    fn a_note_does_not_affect_the_category_check() {
        let entries = parse("2026-03-01 -1.00 food Bad-Note!\n").unwrap();
        assert_eq!(entries[0].category, "food");
    }
}
