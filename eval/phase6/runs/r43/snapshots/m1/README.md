# budget

`budget` reports on a personal budget kept in a plain text file. It prints a summary of the
whole file, or the totals of one month broken down by category.

`fixtures/budget.txt` is an example budget file.

## Usage

    budget summary FILE
    budget month FILE YYYY-MM

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

- `summary` prints the number of entries, the total income, the total spending (as a positive
  amount) and the balance, which is income minus spending.
- `month` prints the total of each category that has entries in the given month, lowest total
  first and equal totals by name, then the month's total as `TOTAL`. Each line is the category
  name left-aligned in 20 characters, a space, and the amount right-aligned in 10. A month with no
  entries prints only `TOTAL` with `0.00`.

Amounts always have at least one digit before the point and exactly two after it, with a `-`
when negative.

## Budget file format

Each line is an entry:

    DATE AMOUNT CATEGORY [NOTE]

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces (tabs are not separators). Anything after the
  category is a note, which is ignored.
- Empty lines, lines of spaces, and lines whose first field starts with `#` are ignored.
- `DATE` is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- `AMOUNT` is an optional `+` or `-`, then 1 to 7 digits, a point and exactly two digits. It
  cannot be zero. Negative amounts are spending, positive amounts income.
- `CATEGORY` is 1 to 20 characters, each a lowercase letter (`a`-`z`), a digit or `-`.
- Entries must be in date order. An entry dated before the entry above it is an error. Entries
  may share a date.

Lines may end in `\n` or `\r\n`. A file that is not valid UTF-8 is still read: the bad bytes are
treated as invalid text, so they only matter where they fall in a field (for example, inside a
comment or note they are ignored).

## Errors

Errors go to stderr, with nothing on stdout, and the exit status is 1. Success exits with 0.

- A bad line is reported as `error: line N: PROBLEM`, where `N` is the line number (the first
  line is 1). The first bad line in the file is the one reported. `PROBLEM` is one of:
  - `expected DATE AMOUNT CATEGORY`: fewer than three fields;
  - `bad date`;
  - `bad amount`;
  - `bad category`;
  - `out of date order`.
- `error: cannot read FILE`, with `FILE` as given, when the file cannot be read.
- `error: usage: budget summary FILE | budget month FILE YYYY-MM` for an unknown command, the
  wrong number of arguments, or a month that is not `YYYY-MM` with a year from 2000 to 2099 and a
  month from 01 to 12. The month is checked before the file is opened.

## Code layout

- `src/main.rs`: runs `budget::cli::run` and prints its output or error.
- `src/cli.rs`: argument handling, reading the file, choosing the report.
- `src/ledger.rs`: parses and validates budget files (`parse`, `parse_date`, `parse_month`).
- `src/report.rs`: builds the `summary` and `month` text.
- `src/amount.rs`: parses amounts into cents and formats them.
- `tests/`: unit-style tests of each module (`amount.rs`, `ledger.rs`, `report.rs`) and end-to-end
  tests that run the built binary (`cli.rs`).

Amounts are stored as whole cents (`i64`), so no rounding happens.

## Build, run and test

A Cargo project that uses only the standard library. It needs Rust 1.87 or newer. From the project
directory:

    cargo run -- summary fixtures/budget.txt
    cargo run -- month fixtures/budget.txt 2026-03
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
