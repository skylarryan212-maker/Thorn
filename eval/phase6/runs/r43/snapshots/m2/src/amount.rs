//! Money amounts, held as whole cents.

/// Parses an AMOUNT field such as `+2500.00`, `-54.20` or `7.05` into cents.
///
/// The sign is optional. The whole part has 1 to 7 digits, and exactly two
/// digits follow the point. Zero is rejected. Anything else gives `None`.
pub fn parse(field: &str) -> Option<i64> {
    let (negative, unsigned) = if let Some(rest) = field.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = field.strip_prefix('+') {
        (false, rest)
    } else {
        (false, field)
    };

    let (whole, fraction) = unsigned.split_once('.')?;
    if !(1..=7).contains(&whole.len()) || !all_digits(whole) {
        return None;
    }
    if fraction.len() != 2 || !all_digits(fraction) {
        return None;
    }

    let whole: i64 = whole.parse().ok()?;
    let fraction: i64 = fraction.parse().ok()?;
    let cents = whole * 100 + fraction;
    if cents == 0 {
        return None;
    }
    Some(if negative { -cents } else { cents })
}

/// Formats cents as an amount: at least one digit before the point, exactly
/// two after it, and a leading `-` when negative.
pub fn format(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let magnitude = cents.unsigned_abs();
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}

fn all_digits(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}
