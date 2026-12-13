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

/// A tyre compound. The order is the order of output: soft, medium, hard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tyre {
    Soft,
    Medium,
    Hard,
}

impl Tyre {
    /// The letter used in lap files and in output.
    pub fn letter(self) -> &'static str {
        match self {
            Tyre::Soft => "S",
            Tyre::Medium => "M",
            Tyre::Hard => "H",
        }
    }

    pub fn from_letter(text: &str) -> Option<Tyre> {
        match text {
            "S" => Some(Tyre::Soft),
            "M" => Some(Tyre::Medium),
            "H" => Some(Tyre::Hard),
            _ => None,
        }
    }
}

/// One timed lap. `tyre` is `None` exactly when the file has no tyre column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lap {
    pub driver: String,
    pub number: u32,
    pub ms: u32,
    pub tyre: Option<Tyre>,
}

/// One driver's results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverStats {
    pub driver: String,
    pub laps: usize,
    pub best_ms: u32,
    pub mean_ms: u32,
    pub median_ms: u32,
    /// The tyres the driver used, in the order S, M, H.
    pub tyres: Vec<Tyre>,
}

/// One driver's results on one tyre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TyreStats {
    pub driver: String,
    pub tyre: Tyre,
    pub laps: usize,
    pub best_ms: u32,
    pub mean_ms: u32,
}
