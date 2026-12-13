# budget

`budget` reports on a personal budget kept in plain text files. Users keep one budget file per
account, and every report covers all the files named on the command line. It prints a summary,
the totals of one month broken down by category, or a check of one month's spending against
limits.

`fixtures/budget.txt` and `fixtures/extra.txt` are example budget files, and `fixtures/limits.txt`
is an example limits file.

## Usage

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ budget month 2026-03 fixtures/budget.txt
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
- `check` compares a month's spending with the limits in `LIMITS` (see below).

Amounts always have at least one digit before the point and exactly two after it, with a `-`
when negative.

## Several budget files

Every command takes one or more budget files, at the end of the command line. The entries of all
the files are treated as one budget:

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

- Each file must be in date order by itself. The entries of different files may interleave.
- Files are read and checked in the order they are named. The same file given twice is counted
  twice.

## Spending limits

`budget check LIMITS YYYY-MM FILE...` compares one month's spending, across all the budget files,
with a set of limits.

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

A limits file has one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Blank lines, lines of spaces, and lines whose first field starts with `#` are ignored.
- `CATEGORY` follows the budget-file rules (1 to 20 lowercase letters, digits or `-`).
- `AMOUNT` is 1 to 7 digits, a point and exactly two digits. It has no sign and cannot be zero.
- A category has at most one limit.

A category's spending in the month is the sum of its negative amounts in that month, without the
sign. Income does not count towards spending. `check` prints one line for each category whose
spending is over its limit, largest excess first and equal excesses by name:
`CATEGORY over by EXCESS (spent SPENT of LIMIT)`. A category spent exactly its limit is not over.
If no category is over, it prints `within limits`. Categories without a limit are not checked.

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

- A bad line in a budget file is reported as `error: PATH line N: PROBLEM`. `PATH` is the file
  name as given on the command line, and `N` is the line number (the first line is 1). The first
  bad line in the file is the one reported. `PROBLEM` is one of:
  - `expected DATE AMOUNT CATEGORY`: fewer than three fields;
  - `bad date`;
  - `bad amount`;
  - `bad category`;
  - `out of date order`.
- A bad line in a limits file is reported the same way, `error: PATH line N: PROBLEM`, with the
  limits file's name as given. `PROBLEM` is one of:
  - `expected CATEGORY AMOUNT`: not exactly two fields;
  - `bad category`;
  - `bad amount`;
  - `duplicate category`: the category already has a limit.
- `error: cannot read PATH`, with `PATH` as given, when a file cannot be read.
- `error: usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...`
  for an unknown command, a missing file, or a month that is not `YYYY-MM` with a year from 2000 to
  2099 and a month from 01 to 12.

The arguments are checked first: the usage message and the month come before any file is opened.
Then the files are read and checked in the order they are named, and the first error is reported.
For `check`, the limits file is named first, so its error comes before any budget file's error.

## Code layout

- `src/main.rs`: runs `budget::cli::run` and prints its output or error.
- `src/cli.rs`: argument handling, reading the files, choosing the report.
- `src/error.rs`: the `ParseError` for a bad line, displayed as `line N: PROBLEM`.
- `src/ledger.rs`: parses and validates budget files (`parse`, `parse_date`, `parse_month`).
- `src/limits.rs`: parses and validates limits files.
- `src/report.rs`: builds the `summary`, `month` and `check` text.
- `src/amount.rs`: parses amounts into cents and formats them.
- `tests/`: unit-style tests of each module (`amount.rs`, `ledger.rs`, `limits.rs`, `report.rs`)
  and end-to-end tests that run the built binary (`cli.rs`).
- `fixtures/`: example budget files (`budget.txt`, `extra.txt`) and a limits file (`limits.txt`).

Amounts are stored as whole cents (`i64`), so no rounding happens.

## Build, run and test

A Cargo project that uses only the standard library. It needs Rust 1.87 or newer. From the project
directory:

    cargo run -- summary fixtures/budget.txt
    cargo run -- month 2026-03 fixtures/budget.txt fixtures/extra.txt
    cargo run -- check fixtures/limits.txt 2026-03 fixtures/budget.txt fixtures/extra.txt
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
