//! Budget file entries and their parser.

/// One line of a budget file. The amount is in cents: negative is spending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub date: String,
    pub cents: i64,
    pub category: String,
}

fn is_leap(year: u32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// `YYYY-MM-DD`, an existing date in 2000..=2099.
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let year: u32 = s[..4].parse().unwrap();
    let month: u32 = s[5..7].parse().unwrap();
    let day: u32 = s[8..].parse().unwrap();
    if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
        return false;
    }
    let days = match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (1..=days).contains(&day)
}

/// Optional sign, 1-7 digits, a point, exactly two digits, not zero. Returns cents.
pub fn parse_amount(s: &str) -> Option<i64> {
    let (negative, rest) = match s.as_bytes().first()? {
        b'+' => (false, &s[1..]),
        b'-' => (true, &s[1..]),
        _ => (false, s),
    };
    let (whole, frac) = rest.split_once('.')?;
    if whole.is_empty() || whole.len() > 7 || frac.len() != 2 {
        return None;
    }
    if !whole.bytes().chain(frac.bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let cents = whole.parse::<i64>().ok()? * 100 + frac.parse::<i64>().ok()?;
    if cents == 0 {
        return None;
    }
    Some(if negative { -cents } else { cents })
}

/// 1 to 20 characters, each a lowercase letter, a digit or `-`.
pub fn valid_category(s: &str) -> bool {
    (1..=20).contains(&s.len())
        && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Parses a whole budget file. The error is `line N: PROBLEM` for the first bad line.
pub fn parse_budget(text: &str) -> Result<Vec<Entry>, String> {
    let mut entries: Vec<Entry> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let err = |problem: &str| format!("line {}: {}", i + 1, problem);
        let fields: Vec<&str> = line.split(' ').filter(|f| !f.is_empty()).collect();
        if fields.is_empty() || fields[0].starts_with('#') {
            continue;
        }
        if fields.len() < 3 {
            return Err(err("expected DATE AMOUNT CATEGORY"));
        }
        if !valid_date(fields[0]) {
            return Err(err("bad date"));
        }
        let cents = parse_amount(fields[1]).ok_or_else(|| err("bad amount"))?;
        if !valid_category(fields[2]) {
            return Err(err("bad category"));
        }
        if entries.last().is_some_and(|prev| fields[0] < prev.date.as_str()) {
            return Err(err("out of date order"));
        }
        entries.push(Entry {
            date: fields[0].to_string(),
            cents,
            category: fields[2].to_string(),
        });
    }
    Ok(entries)
}
