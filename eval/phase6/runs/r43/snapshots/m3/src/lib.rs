//! `budget` reports on a personal budget kept in a text file.
//!
//! - [`ledger`] reads and validates budget files.
//! - [`report`] builds the `summary` and `month` reports.
//! - [`cli`] handles the command line.
//! - [`amount`] parses and formats money amounts.

pub mod amount;
pub mod cli;
pub mod error;
pub mod ledger;
pub mod limits;
pub mod report;
