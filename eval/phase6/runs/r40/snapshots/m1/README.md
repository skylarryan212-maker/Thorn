# budget

`budget` reports on a personal budget kept in a plain text file. It prints a
summary of the whole file, or the totals for one month by category.

`fixtures/budget.txt` is an example budget file.

## Usage

    budget summary FILE
    budget month FILE YYYY-MM

`summary` prints the number of entries, the total income, the total spending
(as a positive amount) and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`month` prints the total of each category that has entries in that month, the
lowest total first and equal totals by name, then the month's total as `TOTAL`.
Each line is the name left-aligned in 20 characters, a space, and the amount
right-aligned in 10:

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

A month without entries prints only the `TOTAL` line, with `0.00`.

Amounts are printed with at least one digit before the point, exactly two
after it, and a `-` when negative. Negative amounts in the file are spending,
positive amounts are income.

## The budget file

Each line is an entry:

    DATE AMOUNT CATEGORY [NOTE]

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces (tabs are not separators).
  Anything after the category is a note, which is ignored.
- Empty lines, lines of only spaces, and lines whose first field starts with
  `#` are ignored.
- `DATE` is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- `AMOUNT` is an optional `+` or `-`, then 1 to 7 digits, a point and exactly
  two digits. It may not be zero.
- `CATEGORY` is 1 to 20 characters, each a lowercase ASCII letter (`a`-`z`), a
  digit or `-`.
- Entries must be in date order. An entry may share a date with the entry
  above it.

Lines may end with `\n` or `\r\n`. A UTF-8 byte order mark at the start of the
file is ignored.

## Errors

Errors go to stderr, nothing goes to stdout, and the exit status is 1. Each
message starts with `error: `.

- A bad line is reported as `line N: PROBLEM`, where `N` is the line number
  (the first line of the file is 1). `PROBLEM` is one of:
  - `expected DATE AMOUNT CATEGORY` (fewer than three fields)
  - `bad date`
  - `bad amount`
  - `bad category`
  - `out of date order`

  The first bad line is the one reported.
- `cannot read FILE`, with `FILE` as given, when the file cannot be read.
- The usage message, for an unknown command, a wrong number of arguments, or a
  month that is not `YYYY-MM` with a year from 2000 to 2099 and a month from 01
  to 12:

        usage: budget summary FILE | budget month FILE YYYY-MM

The arguments are checked before the file is read.

## Code

    src/main.rs     reads the arguments, prints the output or the error
    src/lib.rs      the library crate, exports the modules below
    src/cli.rs      picks the command, checks arguments, reads the file
    src/parse.rs    the file format: dates, amounts, categories, line checks
    src/report.rs   the summary and month reports and amount formatting
    tests/cli.rs    runs the built binary and checks output and exit status

The program uses only the Rust standard library.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt
    cargo run -- month fixtures/budget.txt 2026-03
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)

`cargo test` runs the unit tests in `src/` and the integration tests in
`tests/cli.rs`. The integration tests write their small budget files under
`target/` and delete them after each check.
