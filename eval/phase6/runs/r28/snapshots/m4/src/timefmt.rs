/// Formats a lap time as m:ss.mmm.
pub fn clock(ms: u32) -> String {
    format!("{}:{:02}.{:03}", ms / 60_000, ms % 60_000 / 1000, ms % 1000)
}

/// Formats a time difference as +s.mmm.
pub fn gap(ms: u32) -> String {
    format!("+{}.{:03}", ms / 1000, ms % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_pads_seconds_to_two_digits() {
        assert_eq!(clock(0), "0:00.000");
        assert_eq!(clock(9_005), "0:09.005");
        assert_eq!(clock(65_123), "1:05.123");
        assert_eq!(clock(69_000), "1:09.000");
        assert_eq!(clock(600_000), "10:00.000");
        assert_eq!(clock(86_400_000), "1440:00.000");
    }

    #[test]
    fn gap_shows_seconds_and_milliseconds() {
        assert_eq!(gap(1), "+0.001");
        assert_eq!(gap(765), "+0.765");
        assert_eq!(gap(1_500), "+1.500");
    }
}
