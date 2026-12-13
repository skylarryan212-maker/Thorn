/// Formats a lap time as m:ss.mmm.
pub fn clock(ms: u32) -> String {
    format!("{}:{:02}.{:03}", ms / 60_000, ms % 60_000 / 1000, ms % 1000)
}

/// Formats a time difference as +s.mmm.
pub fn gap(ms: u32) -> String {
    format!("+{}.{:03}", ms / 1000, ms % 1000)
}
