//! `budget`: reports on a personal budget kept in a text file.
//!
//! - [`parse`] reads the file format into [`parse::Entry`] values.
//! - [`limits`] reads a file of monthly spending limits.
//! - [`report`] formats the `summary`, `month` and `check` reports.
//! - [`cli`] runs a command given its arguments.

pub mod cli;
pub mod limits;
pub mod parse;
pub mod report;
