//! `budget`: reports on a personal budget kept in a text file.
//!
//! - [`parse`] reads the file format into [`parse::Entry`] values.
//! - [`report`] formats the `summary` and `month` reports.
//! - [`cli`] runs a command given its arguments.

pub mod cli;
pub mod parse;
pub mod report;
