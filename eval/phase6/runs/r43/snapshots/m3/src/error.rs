//! The error for a bad line in a budget or limits file.

use std::fmt;

/// A problem with one line of a file: the line number (the first line is 1)
/// and what is wrong with it. Displays as `line N: PROBLEM`.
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
