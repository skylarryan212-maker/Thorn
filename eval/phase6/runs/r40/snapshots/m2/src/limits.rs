//! Reading limits files: each line is `CATEGORY AMOUNT`, a monthly spending limit.

use crate::parse::{fields_of, is_category, is_ignored, parse_magnitude};
use std::fmt;

/// A monthly spending limit for one category. `cents` is positive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    pub category: String,
    pub cents: i64,
}

/// A line that breaks the limits format, with its 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitsError {
    pub line: usize,
    pub problem: &'static str,
}

impl fmt::Display for LimitsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "limits line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for LimitsError {}

/// Parses the text of a limits file.
///
/// Blank lines, lines of only spaces and lines whose first field starts with
/// `#` are skipped, as in budget files. Each other line is `CATEGORY AMOUNT`,
/// and a category may appear only once. The first bad line is reported.
pub fn parse_limits(text: &str) -> Result<Vec<Limit>, LimitsError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut limits: Vec<Limit> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let fields = fields_of(line);
        if is_ignored(&fields) {
            continue;
        }
        let number = index + 1;
        let fail = |problem| LimitsError {
            line: number,
            problem,
        };
        let limit = parse_fields(&fields).map_err(fail)?;
        if limits.iter().any(|l| l.category == limit.category) {
            return Err(fail("duplicate category"));
        }
        limits.push(limit);
    }
    Ok(limits)
}

/// Checks the two fields of one limit, in the order the format reports problems.
fn parse_fields(fields: &[&str]) -> Result<Limit, &'static str> {
    if fields.len() != 2 {
        return Err("expected CATEGORY AMOUNT");
    }
    if !is_category(fields[0]) {
        return Err("bad category");
    }
    let cents = parse_magnitude(fields[1]).ok_or("bad amount")?;
    Ok(Limit {
        category: fields[0].to_string(),
        cents,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(category: &str, cents: i64) -> Limit {
        Limit {
            category: category.to_string(),
            cents,
        }
    }

    #[test]
    fn parses_limits_with_comments_and_blank_lines() {
        let text = "\
# monthly limits
food 200.00

transport 30.00

   # indented comment
rent 950.00
fun 50.00
";
        assert_eq!(
            parse_limits(text).unwrap(),
            vec![
                limit("food", 20_000),
                limit("transport", 3_000),
                limit("rent", 95_000),
                limit("fun", 5_000),
            ]
        );
    }

    #[test]
    fn empty_limits_file_has_no_limits() {
        assert_eq!(parse_limits("").unwrap(), Vec::new());
        assert_eq!(parse_limits("# nothing yet\n").unwrap(), Vec::new());
    }

    #[test]
    fn amounts_are_unsigned_and_nonzero() {
        assert_eq!(parse_limits("food 0.01\n").unwrap(), vec![limit("food", 1)]);
        assert_eq!(
            parse_limits("food 9999999.99\n").unwrap(),
            vec![limit("food", 999_999_999)]
        );
        for amount in [
            "+5.00",
            "-5.00",
            "0.00",
            "5",
            "5.5",
            "5.555",
            "12345678.00",
            ".50",
            "5.",
        ] {
            let text = format!("food {amount}\n");
            let err = parse_limits(&text).unwrap_err();
            assert_eq!(
                err,
                LimitsError {
                    line: 1,
                    problem: "bad amount"
                },
                "amount {amount}"
            );
        }
    }

    #[test]
    fn problems_are_reported_with_line_numbers() {
        let cases: &[(&str, usize, &str)] = &[
            ("food\n", 1, "expected CATEGORY AMOUNT"),
            ("food 5.00 extra\n", 1, "expected CATEGORY AMOUNT"),
            ("\n# ok\nfood 5.00\nFood 5.00\n", 4, "bad category"),
            ("food 5.00\nfood 6.00\n", 2, "duplicate category"),
        ];
        for (text, line, problem) in cases {
            let err = parse_limits(text).unwrap_err();
            assert_eq!(
                err,
                LimitsError {
                    line: *line,
                    problem
                },
                "input {text:?}"
            );
            assert_eq!(err.to_string(), format!("limits line {line}: {problem}"));
        }
    }

    #[test]
    fn problems_are_checked_in_order() {
        // Wrong field count beats everything else.
        let err = parse_limits("Food\n").unwrap_err();
        assert_eq!(err.problem, "expected CATEGORY AMOUNT");
        // Bad category beats bad amount.
        let err = parse_limits("Food 0.00\n").unwrap_err();
        assert_eq!(err.problem, "bad category");
        // Duplicate is only checked on a valid line.
        let err = parse_limits("food 5.00\nfood 0.00\n").unwrap_err();
        assert_eq!(err.problem, "bad amount");
    }

    #[test]
    fn first_bad_line_is_reported() {
        let err = parse_limits("food 5.00\nbad\nalso bad\ntwo 5.00\nfood 1.00\n").unwrap_err();
        assert_eq!(
            err,
            LimitsError {
                line: 2,
                problem: "expected CATEGORY AMOUNT"
            }
        );
    }

    #[test]
    fn a_byte_order_mark_and_crlf_are_accepted() {
        let limits = parse_limits("\u{feff}food 5.00\r\nrent 9.00").unwrap();
        assert_eq!(limits, vec![limit("food", 500), limit("rent", 900)]);
    }
}
