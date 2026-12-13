use std::fmt;

/// A problem with the command line or the input file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LapsError(pub String);

impl fmt::Display for LapsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LapsError {}

pub type Result<T> = std::result::Result<T, LapsError>;

/// One timed lap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lap {
    pub car: String,
    pub number: u32,
    pub ms: u32,
}

/// One car's results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarStats {
    pub car: String,
    pub laps: usize,
    pub best_ms: u32,
    pub mean_ms: u32,
    pub median_ms: u32,
}
